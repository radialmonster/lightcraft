# 5558-d6 (pull request #5558, thread PRRT_kwDOU1ac_M7JK9GD)

Branch claude/5558-d6: head d5acaf2b3b3f180e7994c881219f493b574b227f, base c90702511 (claude/5558-d5; no merge of main). One commit.

## Confirmation
- Against the merge base 2c204b43b this pull request changes the white balance estimate of ERF and MEF (crates/raw/src/wb_estimate.rs rewritten: cell grid, per-cell clipping, active-area black, monochrome detection; the MEF RGB-preview path and the ERF JPEG path both go through it) and adds one for CRW (covered by d5). No other format's gains change.
- Older copies really reach legacy_dng_matches: ERF and MEF estimates exist since 2026-10-12 (a6d048be8, 9181aa0b6), while records kept only the input hash until probe_legacy_dng arrived on 2026-12-13 (b086be2c8). Those copies were written with the old estimate as AsShotNeutral (and, without colour matrices, with colour tags fitted at those gains), so the rebuilt reference with the new estimate differs and Restore refused the genuine original.

## Root cause
legacy_dng_matches rebuilt the reference only with the current estimate (or, for a CRW, none). For an estimated ERF or MEF the older copy's AsShotNeutral cannot match it.

## What changed
- crates/engine/src/import/job.rs: one rule beside the CRW one. When the current reference does not match and the source is an ERF or MEF whose gains are estimated (wb_estimated), a second reference is built from the same source with the gains read back from the stored copy's AsShotNeutral (green = 1; neutral and gains must be finite and positive). Recorded gains, CRW and every other format never take this way. The second reference goes through the unchanged restore_reference, so colour tags fitted from the white balance follow from that value; samples, levels and all other tags still go through the exact same_dng_image check.
- The stored DNG is now decoded once per check (it was decoded once per reference before).

## Tests
- New: import::job::tests::restore_verifies_an_erf_or_mef_copied_as_dng_with_an_older_estimate. For ERF and MEF, with the file's colour matrices and with fitted colour tags: the current copy and a copy with an older, different estimate restore; recorded gains, a changed other tag (BaselineExposure), a changed sample, and a CRW or NEF with another white balance are refused.
- Run with the fix reverted (older_estimate forced to None): fails at "copy written with an older estimate". With the fix: passes. The d5 CRW test still passes.

## Checks
- Run: cargo test -p lightcraft-engine --lib -- restore legacy dng (176 passed) at RUST_TEST_THREADS=2; cargo fmt -p lightcraft-engine (clean); cargo clippy -p lightcraft-engine --lib --tests -- -D warnings (clean); cargo check --target wasm32-unknown-unknown -p lightcraft-engine (clean; only warnings that predate this, in other files).
- Not run: full engine suite, raw crate tests (raw code untouched), cargo xtask ci, real ERF/MEF files (no corpus here).

## Replies
PRRT_kwDOU1ac_M7JK9GD: Fixed. When the current reference does not match, a CRW whose gains were estimated is also compared with a reference built without the gains, and an ERF or MEF whose gains were estimated with a reference built with the stored copy's own white balance, since this pull request changes their estimate; samples and every other tag still have to match exactly. Recorded gains and other formats never take either way, and tests cover the older copies, the unit CRW case, recorded gains, a changed tag, a changed sample and other formats.
REVIEW: The one new finding is answered on its thread; nothing else changed.

## PR body
Replace the d5 sentence with:
"Restore of an older Copy as DNG record still verifies a raw whose white balance this change estimates differently: a CRW without recorded gains is also compared with a reference built without the estimate, and an ERF or MEF with a reference built with the stored copy's own white balance; samples and all other tags must still match exactly."

## Follow-ups
- None new. Colour tags fitted at the stored gains match only while the fit itself is unchanged since the copy was written; a fit change in another pull request would need the same treatment there.

## PR title
Unchanged.
