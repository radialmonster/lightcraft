# Review lane review-6980-7002

Two reviews, each with its own verdict.

## (a) claude/6980-r2 at 4280429ff (PR #6980, head bbd5c8202; base main 47d9fef1b)

Verdict: NOT CLEAN

### Findings
1. Medium. The changed main test oracle locks in a profile made for another camera. crates/engine/src/lightroom_catalog/tests.rs:4584-4598 (oracle now "the untouched row alone"), crates/engine/src/lightroom_catalog.rs:1138 (offline_start_look) and :1957-1960.
Scenario (verified with a scratch eprintln probe in the main test, removed afterwards): case "our packet true, default preset true". The untouched row alone (9008) ends with meta.camera "Testmaker Synthetic X2" and profile "lut:staged-kept-s1", a LUT restricted to camera "Synthetic S1", kept=false. With r2 the two-row record now ends the same way (profile lut:staged-kept-s1, kept=false). Main's oracle gave the record its own profile with kept=true, as a file import of an X2 file would (probe.rs:42 reads lc:scanCamera before the import look, and profile_fits refuses the S1 profile for it). So the row alone is not what a user should get: it is a raw shown through a profile made for another camera, the case the kept-own-profile rule exists to prevent, and nothing re-fits it later (a reimport keeps the stored import look via file_import_look).
Root cause: an offline record's import look, the single-row case included, is picked before the row's packet supplies the camera (offline_import_defaults runs before merge_catalog_xmp, lightroom_catalog.rs:1960 vs :1990). r2 makes the multi-row case agree with that bug and rewrites the one test that guarded against it.
Fix at the cause: pick (or at least fit) the offline look against the camera the record ends up with, as a file import does from its file, e.g. fit the look's profile with presets::fit_profile/still_kept after the packet as the settings-text path already does (lightroom_catalog.rs:2032), in the single-row and staged paths alike; then keep main's kept/profile expectation in that test. Whether the per-camera preset choice (global A vs camera preset B in r1-review's three-row case) should also follow the composed camera is a maintainer decision; the PR body should state it either way rather than present "the row alone" as settled.

### Nits
- New tests assert some fixture values (camera string, sharpen 61.0 in an_edited_later_row_keeps..., tests.rs ~4810); relations would read better.
- PR body and commit say "The existing test ... now compares with that row imported alone, as its description says": true, but it should also say the case changes from kept-own-profile to the preset's (other camera's) profile.

### Checked, no finding
- staged_look/looked plumbing: untouched rows get the start look, edited rows only after an untouched one (added.looked), neither-rows compose; start_look only for new offline records (start.is_some() && offline); offline_start_look restores develop and import_look and apply_default_look touches nothing else. ImportLook is transient: no catalog, sidecar, undo, cache key, MCP/CLI/web surface; dry run takes the same path. No GPU/HDR/platform/version impact. Extra cost: one preset application per repeated offline path.
- Thread 2 (unreadable later settings): no code change, consistent with main's library rule (tests.rs:4200); new coverage test is fine.
- Hygiene: no CRLF, only the two engine files, no other vendors' names in new prose beyond existing namespace URIs in fixtures.

### Tests
- every_untouched_row_of_a_new_offline_record_gives_it_the_import_look_picked_as_it_was_made and the changed an_untouched_later_row_of_a_staged_record_gives_it_the_rows_own_develop_state fail with lightroom_catalog.rs reverted to 5247b539e and pass on 4280429ff (an_edited_later_row_keeps... passes on both, as expected from r1).

## (b) claude/7002-c1 at 3b545e62e (PR #7002 head 966f88b8f; base main 2c204b43b)

Verdict: NOT CLEAN

### Findings
1. Medium. The fix covers only an error and a cap in the same draw. crates/ui-egui/src/panels/left/local.rs:985-1000 (publish), app.rs:1217 (toast_for replaces any unexpired toast).
Scenario (verified with a scratch test, removed afterwards): draw 1 publishes errors {/a}: toast "Some Local folders could not be listed". Draw 2 (errors unchanged, so already noticed; /c newly capped): toast becomes "Only the first 256 subfolders were opened; ..." and the error toast is gone a frame after it appeared, never told again. Listings arrive in the background, so the error and the cap landing in different draws is the common case, not the rare one.
Root cause: publish replaces an unexpired toast of its own. Fix: when the current toast is still on screen, join the new sentence to it instead of replacing it, as mask_limit_notice does (app.rs:1153-1163), or keep pending notices until shown; then the (true, true) arm is not needed. Extend the test to two consecutive publishes.

### Nits
- The combined sentence is long for a HUD toast; joining two existing strings would also avoid a new translation key.

### Checked, no finding
- Doc change matches admit(): exactly 256 folders are admitted, the 257th is refused and marks the row capped (local.rs:169-177). Reply-not-knowing wording is accurate.
- Not taking a place on localExpansion.capped is consistent with errors/pending.
- No engine/shared code, no version numbers, English only, no CRLF, no scratch files.

### Tests
- a_listing_error_and_a_capped_expansion_in_one_draw_are_both_told fails with publish reverted to 966f88b8f ("the listing error is still told: Only the first 256 subfolders ...") and passes on 3b545e62e. Single context, no shared globals: no race at RUST_TEST_THREADS=2.

## Out-of-scope follow-ups
- Catalogue import: an untouched offline row whose packet names a camera gets a default preset's profile made for another camera. crates/engine/src/lightroom_catalog.rs on main ~1934 (offline_import_defaults before merge_catalog_xmp). Scenario: one untouched row, packet with lc:scanCamera X2, raw default preset naming a LUT restricted to camera S1: record ends with that LUT, kept=false. (Root of (a) finding 1.)
- Toasts in general: toast_for (crates/ui-egui/src/app.rs:1217) silently replaces an unexpired toast; any two notices within a few frames lose the first.
- ui-egui clippy --all-targets fails on main with 20 clippy::drop_non_drop errors in test files (toolchain 1.98), none in files these PRs touch.

## Checks
Ran: cargo fmt --all --check on both (ok). cargo clippy -p lightcraft-engine --all-targets -D warnings on 6980-r2 (ok). RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib lightroom_catalog on 6980-r2 (151 passed). Revert runs above. RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib panels::left::local::tests on 7002-c1 (29 passed plus my probe). cargo clippy -p lightcraft-ui-egui --all-targets -D warnings on 7002-c1: fails with the 20 pre-existing drop_non_drop errors, none in local.rs.
Not run: full engine lib suite, wasm check (no wasm32 target installed here; 6980 changes engine code), cargo xtask ci, integration/mcp/cli suites, full ui-egui suite.
