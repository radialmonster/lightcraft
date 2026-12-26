# 5558-d5 (pull request #5558, thread PRRT_kwDOU1ac_M7JK9GD)

Branch claude/5558-d5: head c90702511714fd72058f132528b0ebb179e4b9cb, base 1ed0b6abe (the pull request head; no merge of main). One commit.

## Root cause
A CRW that records no gains now gets an estimated white balance, which Copy as DNG writes as AsShotNeutral. An older Copy as DNG record that kept only the input hash is verified at Restore by rebuilding a reference DNG from the original CRW (crates/engine/src/import/job.rs probe_legacy_dng / restore_reference) and requiring samples and tags to match exactly. The rebuilt reference now carries the estimate while the older copy carries no AsShotNeutral at all, so Restore rejected a genuine original and the photo stayed deleted.

## What changed
- crates/engine/src/import/job.rs: new legacy_dng_matches. The current reference is tried first; only for a CRW whose gains are marked estimated (wb_estimated) a second reference is built from the same samples with the gains removed, as older copies were written. Both use the unchanged restore_reference and the exact same_dng_image comparison (samples, levels, all sensor and colour tags). The extra source clone happens only for those CRWs.
- Deviation from the brief, on evidence: the brief limited the second reference to estimates that are not unit. Unit gains are written as an AsShotNeutral [1,1,1] tag while no gains write no tag, so the tags differ and a unit-estimate CRW would still have been refused. The test asserts this difference and covers the unit case; the condition is therefore "any estimate on a CRW".
- Same mistake elsewhere in this pull request: Redo (check_dng_redo) compares against the DngImage stored at conversion time, not a rebuilt reference, so it is unaffected. Copy as DNG reuse of an existing DNG next to the raw (find_same_dng) will not reuse an older estimate-less copy; it writes a new one with the estimate, which is correct output, not data loss.

## Tests
- New: import::job::tests::restore_verifies_a_crw_copied_as_dng_before_its_gains_were_estimated. Current copy matches; older estimate-less copy matches; unit estimate vs older copy matches (and the test asserts the tags differ); recorded gains and an ERF estimate still refuse the older copy; changed colour tag and a changed sample are refused.
- Run with the fix reverted (written_without_estimate forced false): fails at "copy written before the estimate". With the fix: passes.

## Checks
- Run: cargo test -p lightcraft-engine --lib with filters restore, legacy, dng (175 passed) at RUST_TEST_THREADS=2; cargo fmt -p lightcraft-engine --check (clean); cargo clippy -p lightcraft-engine --lib --tests -- -D warnings (clean).
- Run: cargo check --target wasm32-unknown-unknown -p lightcraft-engine (clean).
- Not run: full engine suite, raw crate tests (raw code untouched), cargo xtask ci.

## Replies
PRRT_kwDOU1ac_M7JK9GD: Fixed. When the current reference does not match, a CRW whose gains were estimated is also compared with a reference built from the same samples without the gains, as older copies were written; samples and tags still have to match exactly. This applies to unit estimates too, since unit gains are written as an AsShotNeutral tag and none writes no tag; a test covers the older copy, the unit case, and recorded gains, an ERF estimate, a changed tag and a changed sample, which are all still refused.
REVIEW: The one new finding is answered on its thread; nothing else changed.

## PR body
Add this sentence where the body describes Restore or the CRW estimate:
"Restore of an older Copy as DNG record still verifies a CRW without recorded gains: when the reference with the new estimate does not match the stored copy, a second reference built without it is compared, with the same exact sample and tag check."

## Follow-ups
- crates/raw/src/wb_estimate.rs: this pull request also changes the ERF/MEF estimator (cell ratios, monochrome detection, grey-world fallback). An ERF or MEF copied as DNG under the older estimator and kept only as the input hash can now fail the same Restore check (job.rs legacy_dng_matches): the new estimate differs from the stored AsShotNeutral. The older estimator cannot be reproduced, so this needs a decision (for example accept a matching sensor with any AsShotNeutral for those formats) outside this thread.

## PR title
Unchanged.
