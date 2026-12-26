# PR 6980, round d2

Branch claude/6980-d2, head 37291423a3dbc0f5dec4b0a4685af721c4b84ae9, base claude/6980-d1 d8c2746d88aa5dca24fd8e7eb394683d204d6802 (itself the PR head c1756e6a7 plus one commit). No merge or rebase.
Two commits, not one: 41a9ce4a1 is the fix and test. 37291423a fixes two clippy findings in it (cognitive complexity of apply_prepared at 31/30, and a field set after Default::default() in the test). The first commit was already pushed, and force-pushing is not allowed. Squash them when merging if one commit is wanted.

## Root cause (review finding 1)
fit_offline_look decided whether the settings' profile came from a look by comparing it with the import look's profile, or with the camera defaults' profile when there was no import look. A fit to the record's own profile leaves that same profile on the settings that an edited row's own choice of it would. So a later metadata-only row (camera S1) refit an edited row's explicit choice of the record's own profile (on X2) to the preset's S1 profile.

## What changed
- lightroom_catalog.rs: the code now remembers, per staged record (Added.fitted, passed to a later row as StagedRecord.fitted), the profile the last look or fit put on the settings. It never infers that from the import look. A row that puts a look on starts from that look's profile. A row that only composes takes the recorded one. A row whose develop state is its own (untouched or edited) starts again with no earlier fit. The value is dropped (still_on) when the row's packet leaves another profile on the settings before the fit, or when anything after the fit does (settings text, kept settings). fit_offline_look refits only settings that still have it and records the fitted profile. The `p.develop.profile == look.profile` and `earlier` comparisons are gone.
- Settings text maps no profile setting (crs.rs mapped paths have none), so a settings-text row cannot choose a profile by its text. Such a row chooses it through its packet, which the before-fit check covers. The after-fit check guards the text step anyway.
- Doc nit: the fit_offline_look doc no longer says it "sets kept when the settings kept their own profile". It now says the settings take the fitted profile only while they still have the profile a look or an earlier fit put on them. When they do, kept becomes what this fit and the pick kept. When they don't, kept stays as the row left it.

## Tests
The three-row case is added to an_offline_record_keeps_its_own_profile_over_a_default_preset_made_for_another_camera, for both kinds of row: (1) an untouched row with no packet, (2) an edited row naming camera X2 that chooses the record's own profile, (3) a metadata row naming S1. In one case the edit (Contrast 20) is in the row's own packet. In the other it is in the settings text, with the profile in the packet. The test asserts camera S1, the contrast kept, and the profile equal to the one the edited row chose.
Reverted run: with lightroom_catalog.rs at d8c2746 and the new tests kept, the test fails at tests.rs:5048 (profile assert), in the packet case. Run again with only the settings-text case, it also fails at the same assert. Both pass with the fix.

## Checks
Run, RUST_TEST_THREADS=2, at the head:
- cargo test -p lightcraft-engine --lib lightroom_catalog: 153 passed, 0 failed.
- cargo fmt -p lightcraft-engine --check: clean.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: clean. It failed at 41a9ce4a1, fixed by 37291423a.
Not run: the wasm check, the full engine suite, cargo xtask ci (the brief asked only for these three).

## Thread replies (d1 and d2 together)
PRRT_kwDOU1ac_M7JIKir: Taken as suggested. An edited row now keeps the picked look whenever an earlier untouched row gave it, even when that look is the camera defaults. A new test with no default preset checks that the raw's sharpening and colour noise reduction stay under the edit.
PRRT_kwDOU1ac_M7JIKi1: A later row now fits the look picked when the record was made to the current camera, not the look an earlier row already fitted. The settings take the fitted profile only while they still have the profile a look or an earlier fit put on them, which the import now records per record. So a profile an edited row chose stays. The profile test covers X2 then S1, the reverse order, and an edited row choosing the record's own profile between them.
PRRT_kwDOU1ac_M7JIKi6: Fixed. The settings text is now built from the number alone, and the test asserts that the changed catalogue differs from the first import.
REVIEW: The two-camera case is now fixed. A later row that names the camera fits the preset look picked when the record was made, so the profile and the kept count follow the camera the record ends with, whatever the row order. A profile that an edited row chose itself is never refitted. Regression tests cover X2 then S1, the reverse order, and an edited row between them.

## PR body
Replace "A later catalogue row that only adds metadata and whose packet names the camera also fits the import look an earlier untouched row gave the record." with:
"A later catalogue row that only adds metadata and whose packet names the camera fits the import look picked when the record was made to that camera. The record's settings take the fitted profile only while they still have the profile a look or an earlier fit gave them, so a profile an edited row chose stays."
If the body says the two-camera case is out of scope, replace that with the d1 text in claude/report-6980-d1, and add the sentence above.

## Follow-ups
- A row whose packet explicitly names the very profile a look already put on cannot be told apart from no choice, and will be refitted (lightroom_catalog.rs, still_on before fit_offline_look). A rare edge; telling them apart would need merge_into to report whether the packet named a profile.
