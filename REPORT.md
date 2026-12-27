Reviewed: a88a016cf7d62edf598572d7834339c0f8c621eb
Verdict: CLEAN

Review of pull request #5558 as a whole at claude/5558-d9 against merge base 2c204b43b. Since the d8 review's head (9f65cd4d3) the only change is a88a016cf: a stronger test of the white-balance colour list, two new Restore refusals, and the stored DNG decoded after the first reference. No findings; one nit.

Neighbour list (mine, made first)
- with_white_balance_colour_of (camera_preview/colour.rs:466): unchanged; only Restore's older_estimate_matches uses it.
- legacy_dng_matches (import/job.rs:897): order changed. Its callers: probe_legacy_dng (hash check first, on the cancellable verification thread). Its paths: first reference; CRW without estimate (restore_reference); older ERF/MEF (older_estimate_matches, which borrows the decoded copy).
- Copy as DNG reuse (find_same_dng) and Redo (check_dng_redo) call same_dng_image directly: unaffected.
- A stored file that is not a DNG, a failed write or decode of a reference, a damaged copy: all still return false; nothing is written to disk.
- Memory: raw bytes, the source, the written reference bytes, the decoded reference, the decoded copy.
- Catalog, caches, smart previews, opening scan, CPU/GPU, web, CLI/MCP/control channel: not touched by this commit (regression pass below covers the rest of the PR).
Same set as the author's.

Newest commit
- Decode order: `written` is moved into `decoded` and freed once decoded; the copy is decoded afterwards, and `first` is consumed by `same(first)` before any second reference. Peak is now the decoded reference plus the decoded copy (plus source and bytes when a second reference needs them), which is at or below main's (main held the decoded copy while writing and decoding the reference). Result for every input is the same as d8: the only order effect is that a stored file that isn't a DNG now pays for one reference fit and write before "no match" (nit).
- List test (camera_preview/tests.rs:5844-5918): every field off the list gets a k-dependent value, asserted different between kept and other, and the result is checked both ways. The destructuring forces a new field to be handled.
- Restore test (import/job/tests.rs:441-446): refusals for added AnalogBalance and CameraCalibration.

Half-right checks (run here, reverted after)
- analog_balance taken from theirs: the list test fails (tests.rs:5916) and the ERF/MEF restore test fails (job/tests.rs:419, the added AnalogBalance refusal).
- gain_table_map taken from theirs (a field this app's writer doesn't carry): the list test fails. So the tests now catch a field on the wrong side, the d8 review's finding 1. Settled at its root.

Regression pass (whole PR diff vs main; inputs whose result differs)
Unchanged since the d8 review except as above; I rechecked the files outside the newest commit by diff only.
- raw decode: CRW with no gains, neutral or white xy gets an estimate (also in header mode); ERF/MEF estimated only without recorded gains, neutral or white xy; new estimate values; monochrome share in u64. Intended.
- ColorData.wb_estimated: new serde-default field; carried through DcpProfile::applied_to and merge output (false). Intended.
- Smart previews: SOURCE_VERSION 3, but source_version_for keeps every format other than CRW/ERF/MEF at 2, so only those rebuild; an unread original leaves the folder unchecked and is scanned once per run (smart_unread_scans). Intended.
- RENDER_CACHE_VERSION 105 -> 106: every thumbnail re-renders once. Noted by the author; a number main may take is not a finding.
- Restore: estimated CRW also matches a reference without gains (exact); estimated matrix-less ERF/MEF copies take their six white-balance colour fields when well formed (decided trade-off); recorded gains, file matrices and other formats as main; every non-colour difference and now an added AnalogBalance or CameraCalibration refused.
- This commit: no input's result differs from d8.

Outside reader's pass (this commit and the Restore path)
No UI-thread work (verification thread), no success message after partial work, no value saved by one path and used unchecked by another, no reply from current state, no delayed cleanup, no fixed waits or frame counts in the new tests.

Findings
None.

Nits
- crates/engine/src/import/job.rs:908-911: a stored file that isn't a DNG (or doesn't decode) is now rejected only after the first reference is fitted, written and decoded; before, it was rejected first. Same answer, more work on the verification thread for a hash-matched record whose copy was replaced by another file. Cheap fix if wanted: check the copy's format with lightcraft_raw::probe(dng_bytes) before reference_colour, then decode it after `first`.

Reply lines
- The report's reply for PRRT_kwDOU1ac_M7JK9GD, the REVIEW line ("a test gives every field off that list another value and checks it stays this app's, and Restore refuses an added AnalogBalance or CameraCalibration"; "Restore holds no more memory than before") and the PR body sentence are true for the code.

Follow-ups (predate this PR, as the d8 review gave them)
- A change of the colour fit since an older copy still breaks exact Restore for raws with recorded gains and no matrices (import/job.rs restore_reference/reference_colour on main).
- Copies of matrix-less ERFs written before 17e05759b carry no colour matrices and are refused, as on main.

Checks run (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-engine --lib -- restore legacy dng camera_preview smart: 446 passed, 1 ignored.
- Two half-right variants above: fail as described.
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: clean.
- Diff: no CRLF, no other vendors' names in added lines, no scratch files.
Not run: the full engine suite, cargo xtask ci, raw crate tests and clippy (raw crate unchanged since the d8 review, which ran them), wasm check (only engine test code and the order inside one function changed), real CRW/ERF/MEF files (no corpus).
