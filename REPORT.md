# 7019-d2 report

Branch claude/7019-d2, head 7f40dc041 = claude/7019-d1 (c99371b5e) plus two commits: 37108b934 (the fix) and 7f40dc041 (a split of one function so clippy's complexity limit passes, found after the first push; no force-push, so it is a second commit; squash on merge if one is wanted).

## Review finding (claude/report-7019-d1-review, finding 1): a save keeping the file's own profile cut its crs:Look down
Valid, fixed as the review gives it. A save over a sidecar now replaces the file's crs:Look only when it names another profile.
- crates/engine/src/profile_refs.rs: same_profile compares two references, by UUID when both have one, else by normalized name and group.
- crates/engine/src/sidecar.rs: look_kept runs in sidecar_contents between the read and merge_xmp. When the fresh packet and the file name the same profile, crs:Look leaves the owned list and the merge keeps the file's Look byte for byte; when the amounts differ, the file's text gets the fresh amount first. If the amount cannot be set safely, look_kept gives None and today's replace path runs. No craft-libs change.
- crates/engine/src/sidecar/look_amount.rs (new): with_look_amount sets the Look's own Amount. It reads the text with a small tag scanner that resolves namespace prefixes, so it works for any prefix bound to the crs namespace and for the attribute form, the element form, a parseType="Resource" struct and an empty property element with attributes. Only direct members of the Look struct count, so the Amount inside crs:Parameters is never touched. With no Amount it adds an attribute to the Look's description. It gives None for a DOCTYPE, mismatched or unclosed tags, unquoted values, an unbound prefix, two Looks, two Amounts, an Amount that is not a plain number, or a parseType struct without an Amount.
- One condition covers both kinds of profile: the fresh packet has a Look for an unresolved reference and for a resolved imported XMP profile alike, so the resolved case the review listed as a follow-up on main is fixed too. A test covers it.
- docs/xmp-interop.md: the sentence the review named now says a reference to another profile is replaced, and a reference to the photo's profile stays with its other members, with only its amount following. A reference whose amount cannot be found for certain is replaced. Rewrapped to the file's width.

Tests (engine lib):
- tests::look_profiles::a_save_over_a_sidecar_replaces_another_unresolved_reference, extended: A's sidecar now has crs:Parameters (with its own Amount) and crs:Copyright. A rating save keeps them at 100; a save after the amount changes to 60 keeps them with the amount at 60, and a read keeps the photo on A at 60. The switch to B still replaces the Look whole (A's copyright goes). The legacy id-only half is unchanged.
- tests::look_profiles::a_save_keeping_an_imported_profile_keeps_the_files_reference_whole (new): the same for a resolved imported profile (rating save at 80, then amount 50).
- sidecar::look_amount::tests::sets_the_references_own_amount_in_every_form and refuses_what_it_cannot_tell_for_sure (new unit tests of the helper).
Revert runs: with look_kept disabled, both engine tests fail on the members assertion. With the Look kept but the amount not rewritten, both fail on the amount (100 instead of 60, 80 instead of 50). The helper's unit tests test new code and have no earlier state to revert to.

## Checks
Run, passing, RUST_TEST_THREADS=2: cargo fmt --check (engine); cargo clippy -p lightcraft-engine --lib --tests -D warnings; lightcraft-engine lib tests filtered look_amount, look_profiles, sidecar, preset, sync, xmp (665 passed, 1 ignored); cargo check -p lightcraft-engine --target wasm32-unknown-unknown.
Not run: the full engine suite, the develop crate tests (develop is unchanged in this step), cargo xtask ci, ui-egui tests, DNG export and conversion end to end.

## Replies (both commits)
PRRT_kwDOU1ac_M7JIRaO: Fixed. merged now keeps the photo's reference when a partial names the same id without a reference, and still drops it for a different id. A develop test covers merge and preset amounts.
REVIEW: Fixed the save over an existing sidecar. A reference the settings keep now counts as known, so a file's crs:Look naming another profile is replaced by the photo's (name, group, UUID, amount), and a read keeps the new profile. A file's crs:Look naming the photo's own profile is kept with all its members, such as the profile's parameters and copyright, and only its amount follows the settings. Placeholders without a reference keep the file's Look. Engine tests cover both cases, for unresolved and imported profiles, and the doc comments and the xmp-interop text are updated.

## Pull request text
What's New (docs/whats-new.md) stays right: it makes no claim about how a save merges the reference. The PR body is not in my data, so I cannot give it in full. Its claim that every packet writer names the profile from the settings is still true. If the body describes the save over an existing sidecar, add this sentence: "A save over a sidecar replaces its reference only when it names another profile; a reference to the photo's own profile stays as the file has it, with its amount set to the photo's."

## Follow-ups
- crates/engine/src/sidecar.rs (look_kept): a match by UUID keeps the file's name and group. If an imported profile is renamed in this library, a save over a sidecar that names it by the same UUID keeps the old name. Readers resolve by UUID first, so nothing breaks, but the file shows the old name until the profile changes.
- crates/develop/src/presets.rs: the same-id branch in interpolate_object is still redundant with merged (from the earlier step).
