# PR 6980, round d1

Branch claude/6980-d1, head d8c2746d88aa5dca24fd8e7eb394683d204d6802, built on the PR head c1756e6a7342d0cd78efbf50c91678527cb43743 (one commit, no merge).

## Per finding
1. Blocking: an edited row loses the raw camera defaults when no preset is set (lightroom_catalog.rs, AddedRecords::staged). Valid. I took the suggested filter: an edited row gets the picked look back whenever an earlier untouched row gave it (`src.untouched || (edited && added.looked)`), whether or not the look differs from the camera defaults. New test an_edited_row_after_an_untouched_row_of_an_offline_raw_keeps_its_camera_defaults_with_no_preset: with no default preset, an untouched ARW row then a row with a Contrast packet keeps the raw sharpening and colour noise reduction, and contrast changes.
2. Medium: a metadata-only row refits the look that an earlier row already fitted (fit_offline_look). Valid, and the maintainer asked for it too. fit_offline_look now takes the look picked when the record was made (`picked`). A staged record gets it from StagedRecord.picked (Added.look). Otherwise it is this row's start_look, and a record of one row still fits the look it has. The function fits that look to the record's current camera. It puts the fitted profile on the settings while they still have the picked profile or the one an earlier fit gave them. It recomputes `kept` from that fit, plus what the pick itself kept, instead of carrying it over. It always sets the import look again from the fit. The profile test gets the X2-then-S1 case: an untouched X2 row, then a metadata row naming S1, gives the preset's profile in the settings and the import look, and no keptOwnProfile count. It also gets the reverse order, which ends on X2 with the record's own profile, counted.
3. Low: the settings-text variant never changed the contrast (tests.rs). Valid. The text is now built from the number alone, and the test asserts that the changed catalogue differs from the first import.

## Tests that fail without the fix
I reverted lightroom_catalog.rs to the PR head and kept the new tests. Two fail: an_edited_row_after_an_untouched_row_of_an_offline_raw_keeps_its_camera_defaults_with_no_preset (at the sharpening assert, tests.rs:4928) and an_offline_record_keeps_its_own_profile_over_a_default_preset_made_for_another_camera (at the X2-then-S1 profile assert, tests.rs:5008). Finding 3 is a fix to the test itself.

## Checks
Run: cargo test -p lightcraft-engine --lib lightroom_catalog with RUST_TEST_THREADS=2: 153 passed, 0 failed. cargo fmt -p lightcraft-engine --check: clean. cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: clean.
Not run: the wasm check (the wasm32 target is not installed in this container; the change is logic only, in code that already exists), the full engine test suite, cargo xtask ci.

## Thread replies
PRRT_kwDOU1ac_M7JIKir: Taken as suggested: an edited row now keeps the picked look whenever an earlier untouched row gave it, even when that look is the camera defaults. A new test with no default preset checks that the raw's sharpening and colour noise reduction stay under the edit.
PRRT_kwDOU1ac_M7JIKi1: fit_offline_look now fits the look picked when the record was made to the current camera. It puts that look on settings that still have the picked or earlier fitted profile and recomputes the kept count from it. The profile test adds the X2-then-S1 metadata-row case and the reverse order.
PRRT_kwDOU1ac_M7JIKi6: Fixed: the settings text is built from the number alone, and the test now asserts that the changed catalogue differs from the first import.
REVIEW: The two-camera profile-fit case is now fixed. A later row that names the camera fits the preset look picked when the record was made, so the profile and the kept count follow the camera the record ends with, whatever the row order. A regression test covers the X2-then-S1 change.

## PR body
If the body describes the two-camera case as outside the scope of this change, replace that sentence with: "A later row that names the camera fits the import look picked when the record was made, not a look an earlier row already fitted. So the profile and the kept-own-profile count follow the camera the record ends with, whatever the row order. With no default preset, an edited row after an untouched row keeps the raw's camera defaults under its edit."

## Follow-ups
None found.
