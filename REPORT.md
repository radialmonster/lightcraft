# 6980-d8: merge of main into PR #6980 (issue #6953)

Branch claude/6980-d8, head a475ef672 (merge commit). Parents: PR head 963e14358, upstream/main d646a0da8.

## Conflicts and how each was settled
One file, crates/engine/src/lightroom_catalog.rs, four hunks. Other files (lightroom_catalog/tests.rs, presets.rs, sidecar.rs) merged cleanly.

1. merge_catalog_xmp signature. PR adds the `fit` callback and returns whether the packet's profile took effect; main adds `crop_frame` to XmpShape and returns the packet's notes. Settled: both. It keeps `fit` and returns a small struct XmpRead { merged, took_profile, notes } (a 3-tuple of bool and Vec would be easy to misread).
2. merge_catalog_xmp body. PR splits merge_into into merge_metadata, fit, then merge_settings; main sets sc.upright = None, runs prepare_frame(crop_frame) and collects catalog_notes, then calls merge_into. Settled order: main's frame step first (drop the packet's saved Upright, set the stored frame, hold an unframed crop, notes), then metadata, camera fit, develop settings. merge_settings goes through merge_develop, which reads sc.frame, so main's crop turning still applies.
3. Call site in apply_prepared. Settled: the PR's `fit` closure and `before` profile logic, with main's `crop_frame` in XmpShape and main's `if !keep_develop { notes.extend(xmp_notes) }`.
4. library_row_start. Main had copied the edit test inline as `packet_edit` and added "a saved Upright transform is an edit". The PR moved that test into the shared predicate edits_of_its_own, which AddedRecords::staged also uses. Settled: keep the PR's call and move main's has_saved_upright_transform check into edits_of_its_own. A saved Upright now counts as an edit for library photos (as on main) and also for later rows of a record this import adds, which main did not have.

Every caller checked: merge_catalog_xmp (one caller, apply_prepared), edits_of_its_own (library_row_start, AddedRecords::staged), mapped_settings (main's new signature, auto-merged at the PR's call site, and it compiles), sidecar::merge_into/merge_metadata/merge_settings (no signature change in the merge). All of these are private to the engine, so no cfg(windows/macos/wasm32) uses exist (grep).

## Tests
- New: lightroom_catalog::tests::a_later_offline_row_with_only_a_saved_upright_gives_what_it_gives_alone. A new offline record with an edited row (Exposure -0.75), then a later row whose packet has only a saved Upright transform (also beside a slider that holds no number). The record has what the later row gives alone. With the Upright line removed from edits_of_its_own, this test fails, and so does main's a_later_catalog_row_with_only_metadata_in_its_packet_keeps_the_earlier_rows_settings (run, both failed). With the line back, both pass.
- I first wrote the test to also assert that the Upright shows in `unmapped`. A lone UprightTransform_0 with no PerspectiveUpright isn't reported on main either, so I removed that assertion.
- Engine lib tests filtered by lightroom_catalog, sidecar and upright: 449 passed, 0 failed (RUST_TEST_THREADS=2).

## Checks
Ran: cargo fmt --all --check (clean). cargo +stable clippy -p lightcraft-engine -p lightcraft --all-targets -D warnings with rustc 1.101.0 (stable, updated in this run): exit 0. The only warnings were cargo manifest notes (unused workspace fields and dependencies), which predate this change.
Not run: the full engine test suite, ui-egui tests, the wasm check, cargo xtask ci.

## PR text
The d6/d7 sentences about the profile fit still hold. If the PR body says a packet with no develop value it can give the photo is never an edit of its own, add: "a saved Upright transform counts as an edit of the row's own, as main now does for library photos, for records this import adds too." I couldn't read the live PR body: GitHub API access to storytold/lightcraft was refused in this session.

## Follow-ups
None new.
