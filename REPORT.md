# PR #7019 (fix/issue-5771), round d5

Branch claude/7019-d5, head 0f8624e874e575bcbcf3f5878ae2a87e51cd2454, base 7f40dc041253f8434481b74d6d3ba68c9a28319f (the PR head) plus one commit. No merge of main.

## Findings

PRRT_kwDOU1ac_M7JK2E0 (Auto Sync, reference removal): valid. auto_sync_delta (crates/engine/src/lib.rs, profile fix-up after json_delta) dropped the reference key when the active photo's reference went away with its id kept, and `merged` reads an id alone as an older ID-only preset, so photos with the same unresolved id kept theirs. Now the delta carries `"reference": null` when the old settings had an unresolved reference and the new ones have none; ID-only presets and amount-only changes are unchanged. Same mistake looked for in the rest of the PR: the camera rule's `without_profile` (crates/engine/src/presets.rs, PROFILE_CHOICE) stripped id/amount/look but left `reference`, so the new null (or a carried reference) would land on a photo that keeps its own profile and wipe its reference. "reference" is now part of PROFILE_CHOICE. Copy/paste and manual Sync use extract_groups and were left as they are (see follow-ups).

PRRT_kwDOU1ac_M7JK9p5 (amount-less parseType="Resource" Look): valid. with_look_amount (crates/engine/src/sidecar/look_amount.rs) returned None for that form, so the save replaced the whole Look. It now inserts `<p:Amount>x</p:Amount>` as the first member, where p is the prefix the Look element itself is written with (none for a default-namespace Look), copying the members' leading whitespace so it sits on its own line; every other byte is unchanged. An empty `<…Look rdf:parseType="Resource"/>` is still refused, and rdf:parseType values other than "Resource" (Literal, Collection) are now refused instead of being treated as a struct.

## Tests (each run with its fix reverted: all fail)
- engine sidecar::look_amount::tests::sets_the_references_own_amount_in_every_form: two new amount-less resource forms (prefix `c:`, and an indented `crs:` one), asserting removing the inserted member gives back the input exactly. Fails reverted (None).
- engine tests::look_profiles::a_save_keeping_an_imported_profile_keeps_the_files_reference_whole: extended with a save over an amount-less resource Look with Name, Group, UUID, Parameters and Copyright at 70%. Fails reverted (members lost).
- engine tests::look_profiles::auto_sync_carries_a_changed_profile_reference_whole: extended: two photos with the same unresolved id and reference, the active one's reference removed (develop.merge reference null), the other loses it and both keep the id. Fails reverted.
- engine tests::look_profiles::auto_sync_leaves_another_cameras_photo_its_reference (new): active S1 photo leaves its unresolved profile for an S1-only imported profile under Auto Sync; the X2 photo keeps its own id and reference. Fails with PROFILE_CHOICE reverted.
- refuses_what_it_cannot_tell_for_sure: the amount-less resource case moved out (now handled); an empty resource Look and a parseType="Literal" Look added.

## Checks
Run, all passing: cargo fmt --check (engine, develop); cargo clippy -p lightcraft-engine -p lightcraft-develop --lib --tests -D warnings; cargo test -p lightcraft-develop --lib (106); cargo test -p lightcraft-engine --lib, full (4177 passed, 12 ignored) at RUST_TEST_THREADS=2; cargo check --target wasm32-unknown-unknown -p lightcraft-engine (only existing dead-code warnings in other files).
Not run: cargo xtask ci --quick, catalog/ui-egui/mcp/cli suites, integration tests, GPU tests.

## Replies
PRRT_kwDOU1ac_M7JK2E0: Fixed: Auto Sync now sends `"reference": null` when the active photo's reference is removed, so photos with the same unresolved id drop theirs, while ID-only presets and amount-only changes keep each photo's own; the camera rule now leaves the reference out with the profile, so a photo that keeps its own profile keeps its reference. Regression tests cover both.
PRRT_kwDOU1ac_M7JK9p5: Fixed: an amount-less `rdf:parseType="Resource"` Look now gets an Amount member in the prefix the Look is written with, and everything else in the file stays byte for byte; the save-over-sidecar test now covers that form with Parameters and Copyright.
REVIEW: Both new threads were real and are fixed with tests that fail without them; while there, the camera rule's profile stripping now includes the reference so a kept profile keeps its reference, and a non-Resource parseType Look is left to the replace path.

## PR body / docs
docs/xmp-interop.md is updated in the commit. Sentences to add to the PR body:
- "A save over a sidecar whose profile reference is written as a resource struct without an amount adds the amount in the file's own prefix and keeps every other member."
- "Under Auto Sync, removing the active photo's profile reference removes it from the other selected photos that name the same profile; a selected photo that keeps its own profile because of the camera rule keeps its own reference."

## Follow-ups
- Copy/paste and manual Sync (crates/develop/src/presets.rs extract_groups) send no reference key when the source has none, so a source whose reference was removed with its id kept, pasted onto a photo with the same id and a reference, leaves the target's reference. Only reachable by removing a reference while keeping the id (develop.merge with reference null); left alone as it matches the ID-only preset rule.
