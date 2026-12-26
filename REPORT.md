# 6980-d5 report

Branch: claude/6980-d5, head 26495095fe68d43fb48dace8fe335d98027b9c9b, base 37291423a3dbc0f5dec4b0a4685af721c4b84ae9 (the PR head, fix/issue-6953). No merge of main.
Note: the branch has TWO commits on the base, not one: 135ae54ea (the fix and its test) and 26495095f (the same `if` written as a `filter`, because clippy's cognitive-complexity limit on apply_prepared was hit by one). Force-pushing is not allowed here, so squash them when applying.

## Root cause (both threads)
The import decided where the settings' profile came from by comparing values: `still_on` kept `from_look` (the profile a look or a fit put on) whenever the settings' profile was still equal to it. An edited row whose packet names a profile equal to the look's own (thread ...vq0), or whose packet's profile the camera rule left out so the settings kept the look's (thread ...vqv), therefore still looked like "the look's profile". A later metadata row then refitted it to another camera, and in the same row `fit_offline_look` overwrote `kept` with the look's result, dropping the row's own rejection from `keptOwnProfile`.

## What changed
- crates/engine/src/lightroom_catalog.rs: `merge_catalog_xmp` also returns whether the packet's develop settings name a profile (a full settings packet always does; a partial one when its profile group carries id, amount or look). When it does, `from_look` becomes None for that row: no fit replaces the profile in this row or, through `Added.fitted`/`StagedRecord.fitted`, a later one, and what this row kept stays reported. No new field in StagedRecord/Added/StartState (kept small for #6885).
- crates/engine/src/presets.rs: `carries_profile(partial)`, the same profile-group test `profile_left_out` uses (PROFILE_CHOICE).
- Settings text: the catalogue's settings text maps no profile (crs has no profile mapping, so `mapped_settings` and `at_text_defaults` never set or reset it), so the settings-text variant chooses its profile through the packet of the same row; the new test covers that variant.
- Looked through the rest of the PR for the same value-equality provenance: the second `still_on` after the settings text only matters for kept library settings (keep_develop), which never reach `added.add`; `p.import_look`'s equality test is about the look, not a row's choice. No other case.

## Tests
New: lightroom_catalog::tests::a_profile_an_edited_offline_row_names_is_its_own_choice. Three-row case (untouched row, edited row whose packet names the look's S1-only profile with the edit in the packet or in settings text, metadata row naming X2): the record keeps the chosen profile. Two-row case (untouched row naming X2 with an unrestricted preset profile, edited row whose packet names an S1-only profile): profile stays the look's and keptOwnProfile is reported.
With the fix reverted: the three-row case fails (ends on lc.color, the X2 default, instead of the chosen profile); with that loop disabled the two-row case fails at the keptOwnProfile assertion. Both pass with the fix.

## Checks
Ran: cargo fmt --check (engine) ok; cargo clippy -p lightcraft-engine --lib --tests -D warnings ok (after the second commit); RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib -- lightroom_catalog presets: 208 passed, 0 failed, 1 ignored; cargo check --target wasm32-unknown-unknown -p lightcraft-engine ok (pre-existing warnings only).
Not run: full `cargo xtask ci`, full `cargo xtask wasm` across all crates (only engine changed), other crates' tests, Windows leg.

## Replies
PRRT_kwDOU1ac_M7JKvqv: Valid. A row whose packet names a profile now marks the settings' profile as that row's choice, so no fit overwrites what the row kept and the import reports keptOwnProfile; a later camera fit still replaces an earlier fit's result when no row chose the profile. Test: a_profile_an_edited_offline_row_names_is_its_own_choice.
PRRT_kwDOU1ac_M7JKvq0: Valid. Provenance no longer comes from comparing values: a packet that names a profile, even the look's own, makes it the row's choice, which `fitted` no longer carries to later rows, so a metadata row naming another camera leaves it; the settings-text variant (edit in text, profile in the packet) is covered by the same test.
REVIEW: Both new findings had one root cause, deciding a profile's provenance by value equality; it is now decided by whether the row's packet names a profile, and untouched look profiles are still refitted to the final camera (existing tests pass).

## PR body: sentence to add
"A profile an edited row's packet names is that row's choice even when it equals the import look's: a later row never refits it to another camera, and when the camera rule leaves it out the import still counts the profile the record kept."

## Follow-ups
None found.
