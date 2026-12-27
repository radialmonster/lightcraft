Reviewed: a88a016cf7d62edf598572d7834339c0f8c621eb
Verdict: NOT CLEAN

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

Root cause
(Added by the root-cause check of the same head, a88a016cf, over the whole pull request. I found each cause before reading the author's report or the review above. Two fixes treat a symptom, so the verdict is now NOT CLEAN.)

Fixes that remove their cause (no finding)
- Black level offset (wb_estimate.rs:38, Frame::black_at). Cause: BlackLevel::at takes active-area coordinates. raw/src/lib.rs:396 and binned.rs:102 index it that way, but the estimator passed sensor coordinates. The fix translates at the one place the estimator reads black, for both cell means and grey world. No other caller has the mismatch.
- False neutral references (neutral() per preview pixel, monochrome()). Cause: averaging a cell before the neutral test, and treating a grey, toned or accented preview as showing which parts of the scene were neutral. Both are fixed where the references are chosen, for JPEG and MEF RGB previews alike. A grey-layout JPEG goes to grey world in as_shot.
- A damaged CRW that used to probe (convert.rs:33-36). Cause: the estimate made the header probe need the samples. The header result is kept when the full decode fails, and the full decode still reports the damage.

Findings (symptom fixes)
1. crates/raw/src/convert.rs:57-62 (needs_estimate), with smart.rs:420 (source_version_for) and cmd/previews.rs:1285 (Sniff::of) built on the same list. Cause: a raw with no as-shot white (no gains, neutral or white xy) and no colour matrix develops at unit gains. as_shot_white_of falls back to D65, and with no matrix the generic camera model gives gains of 1. The PR's own test (a_coloured_scene_fitted_without_gains_renders_grey_green) and docs show that the fitted look keeps that cast whatever the container. The fix estimates only for a hand-kept list of containers (ERF, MEF, CRW), not for that condition.
   Same fault by another path: at the pinned craft-libs rev, other decoders also return no gains with ColorData::default(). Examples: a Kodak DCS file without its vendor IFD or with zero gains (kodak.rs tests only_this_layout_is_claimed and damaged_files_are_errors), and a CR2 whose maker note has no usable ColorData or WB info (cr2.rs:351; tests at 732-733). I added a probe test in a scratch worktree, not committed. It printed needs_estimate=false for KodakDcs, Cr2, Raf and Nef with no gains. For default colour with no gains it printed has_matrix=false, wb=[1.0, 1.0, 1.0], matrix_is_fallback=true. So such a file still renders grey green, the way a CRW did before this PR.
   Fix at the cause: estimate whenever the raw has no as-shot white and !has_matrix(color) (a CFA mosaic with the samples at hand), for every container. The header probe already decides this first, so files that record gains keep the fast path. Smart-preview staleness then can't be keyed by extension, and the container sniff with its maker list would go with it. One way is to rebuild the proxies of raws with no as-shot white (catalog as_shot_wb is learned from the decode), or to bump every raw proxy once.
2. crates/engine/src/import/job.rs:897-975 (legacy_dng_matches, written_without_estimate, older_estimate, older_estimate_matches). Cause: Restore identifies an older copy by rebuilding it with today's converter and comparing exactly, including colour derived from a version-dependent estimate or fit. The stated purpose (probe_legacy_dng: "the DNG still contains the input's sensor samples") is the identity of the samples, not the colour. The PR adds one exception per era and container: CRW copies without an estimate (CRW only), ERF and MEF copies at the copy's gains (ERF/MEF only), and the copy's colour only when matrix-less. Five rounds (c90702511, d5acaf2b3, 501920819, 9f65cd4d3, a88a016cf) each answered a review finding of this same kind.
   Same fault by another path: (a) A matrix-less raw of any container (per docs/camera-preview-colour.md, every vendor raw but the D60 CRW) copied before a colour-fit change is refused. Its fitted colour tags no longer match exactly. LOOK_VERSION has changed four times on main since legacy Restore landed in b086be2c8 (2026-12-13). The author and review list this as a follow-up, but it is the same cause, in the function this PR rewrote. (b) A CRW copy written by this build is refused once the estimator changes again. older_estimate excludes CRW, and written_without_estimate allows only "no gains".
   Fix at the cause: one rule in legacy_dng_matches. For a source whose colour is derived (estimated gains, or no colour matrix), build the reference at the copy's own AsShotNeutral (none if the copy has none). Take the copy's white-balance and fit colour through with_white_balance_colour_of, and compare everything else exactly, as older_estimate_matches already does. This replaces written_without_estimate and older_estimate with their format lists, and also covers (a) and (b).

Checks for this section
- Run: the probe above (cargo test -p lightcraft-raw --lib root_probe, scratch worktree; 1 passed, output as quoted). I read the pinned craft-libs raw decoders (kodak.rs, cr2.rs, erf.rs, mef.rs, develop/sensor/color.rs as_shot_white) and main's git log for LOOK_VERSION and probe_legacy_dng.
- Not run: a real Kodak DCS or CR2 without gains (no corpus), a Restore of a copy written before a LOOK_VERSION bump (no such file here), and any other suite. No code was changed.
