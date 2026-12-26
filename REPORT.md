# Review of claude/6980-d1, last commit d8c2746d88aa5dca24fd8e7eb394683d204d6802 (PR 6980), against its parent c1756e6a7

Verdict: NOT CLEAN

## Findings

1. Medium, regression: a later metadata-only row replaces an edited row's own choice of the record's own profile with the preset's profile.
crates/engine/src/lightroom_catalog.rs:1164-1172 (fit_offline_look). `earlier` is taken from p.import_look, or the camera defaults' profile when there is none. That is meant to be the profile an earlier fit put on the settings. But after an edited row, settings with that same profile may be the row's own choice. The function can't tell the two apart.
Scenario (default preset whose profile is made for camera S1, offline ARW, three rows of one file): (1) untouched, no packet; (2) edited, our own packet with Contrast 20 and the record's own profile (lc.color), naming camera X2; (3) metadata-only packet naming S1. After row 2 the record has lc.color, contrast 20, and an import look with lc.color, because the fit to X2 gave the look the record's own profile. Row 3: `earlier` is lc.color, the settings have lc.color, so the fit swaps in lut:offline-fit-s1. Row 2's explicit profile is lost. The same happens when import_look is None, where `earlier` falls back to own.profile. A settings-text row that picks the profile has the same problem, because settings text goes on after the fit.
I checked this with a scratch test (not pushed). At d8c2746 the record ends with profile lut:offline-fit-s1, and the test fails. With the parent's lightroom_catalog.rs it ends with lc.color, and the test passes. Rows 1+2 alone give lc.color at both commits.
Root-cause fix: decide `earlier` from what the fit actually did, not from the import look. Record, per staged record (on Added, passed back through StagedRecord), the profile the last fit put on the settings. Clear it when a row's own edit set the profile, which is the case where fit_offline_look's `if` branch did not apply, or where settings text changed the profile afterwards. Then let a later row refit only settings that still have the picked look's profile or that recorded fit profile. Add the three-row case above to an_offline_record_keeps_its_own_profile_over_a_default_preset_made_for_another_camera, and assert that the profile stays the edited row's.

The other findings are settled.
- Thread 1 (edited row loses camera defaults with no preset): the filter is now `src.untouched || (edited && added.looked)` (lightroom_catalog.rs:2352). The picked look with import_look None then returns early in fit_offline_look. The new test covers it, and it fails without the fix, as the author's report says.
- Thread 2 (row-order dependence): fixed for rows that make no edit of their own. The X2-then-S1 and S1-then-X2 tests pass. Finding 1 is the case that remains.
- Thread 3: fixed correctly, and assert_ne!(changed, first) is added.

## Nits
- The fit_offline_look doc (lightroom_catalog.rs:1151) still says it "sets `kept` when the settings kept their own profile". It now overwrites `kept` from the pick and this fit.

## Replies and PR text
- PRRT_kwDOU1ac_M7JIKir and PRRT_kwDOU1ac_M7JIKi6: true.
- PRRT_kwDOU1ac_M7JIKi1 and the REVIEW line describe the code correctly. But "whatever the row order" and "the profile follows the camera the record ends with" also override a profile an edited row chose itself (finding 1). They should be qualified once that is fixed.
- The proposed PR body sentence has the same caveat. I could not check it against the real PR body, because this session has no GitHub API access to storytold/lightcraft.

## Checks
Run, at d8c2746, with RUST_TEST_THREADS=2:
- cargo test -p lightcraft-engine --lib lightroom_catalog: 153 passed.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: clean.
- cargo fmt -p lightcraft-engine --check: clean.
- The scratch test for finding 1, at the head and with the parent's lightroom_catalog.rs, with the results above.
Not run: the wasm check (no wasm32 target installed; the change is logic only), the full engine suite, cargo xtask ci. I did not re-run the author's revert of finding 1's and finding 2's tests; I read them instead.
