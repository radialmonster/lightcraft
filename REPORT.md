# 5558-d9 (pull request #5558, thread PRRT_kwDOU1ac_M7JK9GD)

Branch claude/5558-d9: head a88a016cf7d62edf598572d7834339c0f8c621eb, base 9f65cd4d3 (claude/5558-d8; no merge of main; PR merge base 2c204b43b). One commit.

## Root cause (finding 1 of the d8 review)
The list test gave only baseline_sharpness and illuminant another value in `theirs`, so moving any other unlisted field (analog balance, calibration, white xy, look table, gain table map, kelvin presets, balanced_with, wb_estimated) to the taken side of with_white_balance_colour_of passed every test. The code was right; the test proved less than it said.

## What changed
- crates/engine/src/camera_preview/tests.rs (list test): a `rest(c, k)` helper destructures every ColorData and ProfileLook field (a new field fails to compile until it is handled) and gives each unlisted field a value of its own for k: illuminant, camera calibration, analog balance, white xy, baseline sharpness, kelvin presets, wb_estimated, balanced_with, look table, gain table map. It asserts each differs between ours (k=1) and theirs (k=2), and that the result is theirs' white-balance colour with all of ours' unlisted values, both ways.
- crates/engine/src/import/job/tests.rs (ERF/MEF restore test): refusals for an added AnalogBalance and an added CameraCalibration on older ERF and MEF copies.
- crates/engine/src/import/job.rs (nit 2): legacy_dng_matches decodes the stored DNG only after the first reference is written and decoded, so the written bytes are gone first; as on main, at most the decoded reference and the decoded copy are held. A stored file that isn't a DNG still gives "no match".
- No other code changes.

## Neighbour list
- with_white_balance_colour_of: not changed; only Restore uses it (older_estimate_matches).
- legacy_dng_matches: changed (order only). Its two second-reference paths (CRW without estimate, older ERF/MEF) use the same decoded copy as before: covered by the restore, legacy and dng tests.
- probe_legacy_dng, Copy as DNG reuse (find_same_dng), Redo (check_dng_redo): not affected, because they don't call the changed code or call same_dng_image directly.
- Failure part way: a failed write or decode of the reference, or a non-DNG copy, still returns false; nothing is written anywhere.
- Catalog, caches, smart previews, CPU/GPU, web worker, CLI/MCP/control channel: not affected by this commit.

## Tests and half-right versions
- With a temporary switch (not committed) I moved each unlisted field in turn to the taken side: illuminant, camera_calibration, analog_balance, as_shot_white_xy, baseline_sharpness, kelvin_presets, wb_estimated, balanced_with, look_table, gain_table_map. The list test fails for all 10 (at its result assertion). The ERF/MEF restore test also fails for illuminant, camera_calibration ("Erf [1.45, 1.0, 0.95]: an added CameraCalibration"), analog_balance ("... an added AnalogBalance") and baseline_sharpness; the other six are tags this app's DNG writer doesn't write or a reader field, which only the list test can see.
- The new refusals pass on d8's code, as they should (d8 was right); they fail on the half-right list above.
- The decode-order change has no test (memory timing); checked by reading.

## Regression pass (whole PR diff vs main 2c204b43b)
Unchanged from the d8 report and the d8 review: CRW estimate also in header mode; ERF/MEF estimated only without recorded gains, neutral or white xy; new estimate values; wb_estimated serde default; smart-preview source version 3 for CRW/ERF/MEF only; RENDER_CACHE_VERSION 106 (one re-render of every format); Restore of an estimated matrix-less ERF/MEF copy takes its six white-balance fields when well formed (decided trade-off); recorded gains, file matrices and CRW stay exact. This commit: no input gives a different result from d8; peak memory of the Restore check is back to main's order.

## Outside reader's pass (whole diff)
Restore checks run on the cancellable verification thread (cancellable_restore), not the UI thread. The smart-preview sniff runs in refresh_stale's background job; I found no fixed waits or frame counts in the new tests, no success message after partial work, no value saved by one path and used unchecked by another, no reply built from current state, and no delayed cleanup. I read import/job.rs and colour.rs closely and skimmed cmd/previews.rs and smart.rs, which earlier rounds reviewed. No findings.

## Checks
Run (RUST_TEST_THREADS=2):
- cargo test -p lightcraft-engine --lib -- restore legacy dng camera_preview smart: 446 passed, 1 ignored.
- The 10 half-right variants above.
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: clean.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: builds. Its warnings (unused import in face_download.rs, unused RestoreError::Failed in import/job.rs:833 and others) are all on main too.
Not run: the full engine suite, cargo xtask ci, clippy for the raw crate (not changed in this commit), real ERF/MEF/CRW files (no corpus).

## Follow-ups
Unchanged from d8: a change of the colour fit since an older copy still breaks exact Restore for raws with recorded gains and no matrices (predates this PR); copies of matrix-less ERFs written before 17e05759b carry no colour matrices and are refused, as on main.

## Reply PRRT_kwDOU1ac_M7JK9GD
The d8 reply is still exactly true; use it unchanged.

## REVIEW line (d6 to d9)
d6 to d9 address the reviews. Older CRW copies are verified exactly against a reference without the estimate. Older ERF/MEF copies are verified exactly when the raw has its own matrices. Without matrices, every non-colour part of the copy is verified exactly and its estimate-derived colour is taken as its own, through a single list of those fields; a test gives every field off that list another value and checks it stays this app's, and Restore refuses an added AnalogBalance or CameraCalibration. Tests use sources with a camera JPEG, and Restore holds no more memory than before.

## PR body (replace the d6/d7 sentence; same as d8)
"Restore of an older Copy as DNG record still verifies a raw whose white balance this change estimates differently. A CRW without recorded gains is also compared, exactly, with a reference built without the estimate. For an ERF or MEF the colour of the copy is not compared, because it was fitted to an older estimate that the raw doesn't record and that can't be rebuilt from the copy's rounded neutral. Its samples, geometry, levels and every tag that doesn't come from the white balance must match exactly, and its colour tags must be well formed. The restored photo keeps the copy's own colour."

## PR title
Unchanged.
