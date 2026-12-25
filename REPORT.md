Review of claude/3434-catalog-settings at b5f0d867584fbe0bbfb035be482a14c9c2ad0fde (Fixes #3434, Part of #3736), against upstream main 7648a6761.

Verdict: NOT CLEAN (one low-severity test gap; the behaviour itself looks right)

What the change does: in apply_prepared, stored_edited (which makes keep_develop skip the catalogue's settings) is now false for a record the file step just made, for a Local photo the file step promoted while untouched (ImportReport.promoted_untouched, taken before promote_photo clears `local`), and for a Local record that is still untouched_local() (original offline, not promoted). Before, keep_develop was true for a record the import had just made, because the file step had stamped `edited` when it read the sidecar or embedded XMP, so the catalogue's settings were never applied.

Which records count as untouched (checked closely):
- untouched_local() (crates/catalog/src/local.rs:108) requires local, not deleted, not a virtual copy, file-backed, and either a fingerprint equal to the browse baseline (any change to develop, history, versions, rating, metadata... breaks it) or, with no baseline, looks_unedited (develop equal to import defaults and no edit time). Edits made in LightCraft therefore always count as touched, so no user edit becomes "untouched". Verified: a_promoted_local_photo_reports_its_preserved_edit still keeps an edit made after browsing.
- promoted_untouched is recorded before promote_photo in commit_batch (crates/engine/src/import/commit.rs:986), so it sees the Local state. Verified.
- Rows that resolve to a record already staged by an earlier row start from planned, and stored_edited is computed from the stored record, so they behave as before.
- just_imported contains only new records and promotions (commit.rs:998, 1123). A file that is already a library record is a Duplicate and is not in it, so a library photo's edits are never treated as made by the import.

Findings
1. Low: no test guards the user-edit side of the new offline-Local path. crates/engine/src/lightroom_catalog.rs:1788 (`!id.untouched_local()`). Scenario: someone changes this to `!id.local` (or loosens untouched_local). A Local photo edited after browsing, whose original is offline at catalogue-import time, then gets the catalogue's settings and loses the edit. I made that change and every lightroom test (226) still passed. The only "edited Local photo keeps its edit" test (a_promoted_local_photo_reports_its_preserved_edit) covers the promoted path, not the offline one. Fix: add an `offline` loop to that test, or an edited case to an_untouched_browsed_photo_takes_the_catalog_develop_over_its_sidecars, asserting the edit is kept and preservedExistingEdits is 1.

Nits
- docs/lightroom-catalog-import.md:84-86 and docs/whats-new.md:13-15: the new lines break the file's wrap width. One line in whats-new is about 170 characters.
- Commit and PR prose say "catalogue" while the docs and whats-new say "catalog". Pick one.

Out-of-scope follow-ups
- Browsed photo that was only rated or flagged keeps its sidecar develop over the catalogue's. crates/catalog/src/local.rs:108 on main: any change breaks the fingerprint, so a browsed raw that was only starred is "touched". The catalogue import then skips the catalogue's settings for it and counts a preserved edit, although develop was never changed. This errs on the safe side and loses nothing, but it is the same #3434 symptom for those photos.
- Local records with no baseline (browsed before fingerprints existed) whose sidecar gave them settings fail looks_unedited (develop differs from the import defaults), so they too keep the sidecar's settings over the catalogue's. Same file and line. Safe, but incomplete.

Draft PR text against the diff: accurate. Its claims are confirmed: both new tests fail without the change, and each half of the condition (promoted_untouched; untouched_local for offline) is needed by the AC-4 test. "A browsed photo changed after browsing is kept as before" is true, but it is tested only for the promoted case (finding 1). No vendor names in the new prose, no CRLF, no scratch files, no unrelated changes. No process, look or cache version touched.

Checks run
- cargo fmt --all --check: pass.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: pass.
- cargo test -p lightcraft-engine --lib (full): 4048 passed, 0 failed, 12 ignored.
- The two new tests with the three source files reverted to main: both fail. Each half reverted on its own: the AC-4 test fails (offline true and offline false respectively).
- Mutation `!id.local` in place of `!id.untouched_local()`: all lightroom tests pass (finding 1).
- cargo xtask wasm: pass (after installing the wasm32 target here).
Not run: workspace-wide clippy and tests, lightcraft-ui-egui tests (not changed), cargo xtask ci full, the Windows/macOS legs, layers/assets/parity (no manifests, assets or tracker changed). RUST_TEST_THREADS=2 was not run separately; the new tests use per-process, per-case temp dirs and no shared ids.
