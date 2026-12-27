Reviewed: 50192081989c1004dd459d388d41bce2120814d7
Verdict: NOT CLEAN

Review of pull request #5558 as a whole at claude/5558-d7 against merge base 2c204b43b. The newest commit (501920819, the bound on the ERF/MEF Restore check) was read most closely and tested with a probe.

Neighbour list (mine, made first)
Restore of hash-only Copy as DNG records (probe_legacy_dng -> legacy_dng_matches -> older_estimate_matches / restore_reference). The full fitted colour path a matrix-less ERF/MEF takes in restore_reference with the raw file's bytes: with_starting_colour -> starting_colour_tags -> starting_colour (camera JPEG pairs: look matrix, ProfileHueSatMap, ProfileToneCurve, baseline exposure) -> dng_colour (ColorMatrix1 from declaring, AsShotNeutral = min gain / gain). How each tag is written: rationals at 1e-6, and the hue/sat and tone tables as f32 FLOAT. The fit without a camera JPEG (no look). ERF/MEF with file matrices. CRW without estimate. Recorded gains and other formats. Copy as DNG reuse (find_same_dng) and Redo (check_dng_redo) through same_dng_image. Memory of restore_reference (raw bytes and source lifetime). wb_estimated in ColorData through serde, catalog DngImage tags and caches.
Compared with the author's list: the author lists the fitted path but only exercises it with empty bytes (no camera JPEG), so the look tables, which real files get, are missing.

Regression pass (whole diff vs main; inputs whose result differs)
- raw decode: a CRW with no recorded gains, neutral or white xy now gets an estimate, in header mode too (full decode; a damaged sensor stream falls back to the header probe). Intended.
- ERF/MEF: estimated only when no gains, AsShotNeutral or AsShotWhiteXY are recorded (main: whenever gains were missing). craft-raw supplies neither for these formats, so real files are unchanged. Intended.
- ERF/MEF estimate values change (wb_estimate rewrite, monochrome share in u64). Intended.
- ColorData.wb_estimated: new serde-default field. Decoded DNGs are false on both sides of every same_dng_image, so Copy as DNG reuse and Redo are unchanged. Intended.
- Smart previews: CRW/ERF/MEF proxies below source version 3 are stale; others are still judged at version 2; unread originals leave the opening scan unmarked, scanned once per run. Intended.
- RENDER_CACHE_VERSION 105 -> 106 re-renders every format once. Noted by the author; acceptable.
- Restore: estimated CRW gets a second reference without gains (exact). Estimated ERF/MEF gets a second reference at the stored neutral: exact with file matrices, within a derived bound without them. The bound is the subject of finding 1.
- restore_reference: the raw file's bytes now stay alive while the reference DNG is written, in every Restore (main dropped them first). See nits.

Findings

1. Major. crates/engine/src/import/job.rs:964-1062 (older_estimate_matches, within_rounding). The derived bound does not hold for the colour real ERF/MEF files get, so most genuine older copies are still refused.
Scenario (probe test, not pushed): a matrix-less ERF (cpp 3, wb_estimated, gains [2,1,1.5]) whose bytes hold a camera JPEG of a coloured patch scene. The fit accepts it, so the DNG carries a ProfileHueSatMap and a ProfileToneCurve. That is the normal case: every ERF has the JPEG its estimate comes from. Copies were written with 60 older gains (R 1.6..2.8, B 1.05..1.9) and passed to legacy_dng_matches with the same bytes: 58 of 60 were refused, and 0 of 60 gains round-tripped. Instrumented reasons, from 6 samples:
 (a) 5 of 6: a table value written as an f32 FLOAT whose +1-step probe fits gave the identical f32, so moved == 0 and job.rs:1056 demands x == y. The copy and the reference then differ by one f32 ulp, e.g. 0.5786089301 vs 0.5786088705 or 1.0077095 vs 1.0077096. "The fit doesn't move it" is decided by a one-sided probe at f32 resolution. A value whose sensitivity is below half an ulp per step can still land on the neighbouring f32 when the true neutral is on the other side of the stored one.
 (b) 1 of 6: a fitted value of -4.5617 differs by 2.10e-5 while the probe gives 1.86e-5. The look fit is not linear at this scale: the true neutral can be up to half a step below the stored one, and only +step was probed. The claimed 1.6x margin does not hold.
Root-cause fix: separate values derived from the gains by provenance, not by whether a probe moved them. Every field dng_colour computes (colour/forward matrices, AsShotNeutral, baseline exposure, hue/sat map, tone curve) always gets the write rounding of both values; pass-through fields (illuminant, baseline sharpness, analog balance, ...) stay exact. Probe both -step and +step per rounded channel and take the larger change. Then measure the bound against preview-fitted sources. If the look fit cannot be bounded this way, the honest alternative for this second reference is to verify identity only by the samples, levels and every non-colour tag, and accept the stored copy's colour as its own. That is a maintainer decision.

2. Medium (the test proves less than it says). crates/engine/src/import/job/tests.rs:332-335. restore_verifies_older_matrixless_erf_and_mef_copies_over_a_grid_of_estimates writes the copies with with_starting_colour(&mut source, &[]) and calls legacy_dng_matches with Vec::new(). With no camera JPEG there is no look fit and no hue/sat or tone table, so only ColorMatrix1 and baseline exposure depend on the gains. This is the same pattern as the d6 finding: a form no real ERF or MEF takes. The half-right fix in the branch passes it, and the probe above fails. It does fail with the comparison made exact again; I ran that (tests.rs:371).
Fix: build the source with camera-JPEG bytes (as camera_preview tests' grey_raw_with_jpeg / tiff_with_jpeg do, with a coloured scene) and assert that the copies are accepted over the grid and that out-of-bound colour is refused.

3. Reply lines not true. PRRT_kwDOU1ac_M7JK9GD and the REVIEW line say that genuine older matrix-less ERF/MEF copies are accepted "within a derived bound" and "tested at the worst case". For files with a camera JPEG (all real ones) that is not so until findings 1-2 are fixed. The proposed PR body sentence overstates it in the same way.

The brief's questions
- Is the tolerance derived rightly for every gain a real camera records? Recorded gains never take this path (older_estimate requires wb_estimated), and the channel skipped is whichever is exactly 1, the minimum gain, so gains below 1 are handled. For estimated gains the rational step and the f32 read-back are accounted correctly. The bound fails on the fit's own behaviour (f32 tables, non-linearity, one-sided probe), not on the gain range.
- Can another picture pass it? No: samples, levels and every non-colour tag are still compared exactly after the colour check (job.rs:1009-1010). Only colour tags have slack, so at worst a copy whose colour tags were altered by less than the probed sensitivity passes.

Nits
- job.rs:1067-1080: restore_reference now borrows the raw file's bytes, so every Restore keeps the file in memory while the reference DNG is written. Main dropped it first, so peak memory rises by the raw's size for every format, not only for estimated ones. The author notes this. Dropping bytes before write_dng in the no-second-reference path would keep main's peak.
- Version numbers (source 3, render 106) may clash with main; not findings.

Out-of-scope follow-ups
- A change to the colour fit since an older copy was written still breaks exact Restore for every matrix-less raw (crates/engine/src/import/job.rs restore_reference on main). It predates this pull request.

Checks run (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-engine --lib -- restore legacy dng: 177 passed.
- The new test with the comparison made exact (within_rounding returns x == y): fails at tests.rs:371, as the author says.
- Probe test with a camera JPEG (above): 58/60 refused; instrumented to classify the reasons. Not committed; the worktree was restored.
- cargo fmt -p lightcraft-engine --check: clean. cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: clean.
- No CRLF in the diff, no scratch files, no other vendors' names in the newest commit.
Not run: the wasm check (the newest commit touches only engine import code), the raw crate suite, the full engine suite, cargo xtask ci, real ERF/MEF files (no corpus here).
