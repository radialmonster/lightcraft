# 7019-d1 report

Branch claude/7019-d1, head c99371b5eaef2c0b39f83f74e6a3bc2b85910fbb = PR head 0f52347b9bc1a97c4b8f5856a5438dac8b8133a6 plus one commit.

## Finding 1 (blocking): a save over an existing sidecar kept the old crs:Look
Valid. Root cause: Session::profile_reference_known (crates/engine/src/sidecar.rs) counted every lut: id this library doesn't have as unknown, so sidecar_contents dropped crs:Look from the owned properties and the merge kept the file's old Look beside the new lc:settings.
Change: a profile whose reference the settings keep (d.profile.unresolved().is_some()) now counts as known, so the fresh crs:Look replaces the file's. Settings with such an id and no stored reference (legacy placeholders) keep today's preservation path. Doc comments on ProfileAtSave::known and profile_reference_known updated; docs/xmp-interop.md now says only settings with no kept reference leave the file's crs:Look, and that kept references replace it. whats-new.md was already right once this is fixed ("also over a photo that named another such profile").
Test: engine tests::look_profiles::a_save_over_a_sidecar_replaces_another_unresolved_reference. Reads a sidecar naming unresolved Look A, gives the photo unresolved B at amount 40 through develop.merge, saves over the file, checks name, group, UUID and amount on disk, reads again and checks the photo stays on B at 40. Then sets an id-only lut:~legacy and checks a save keeps the file's Look. Fails without the fix (the file still names Profile A, Pack A, aaaa..., 100).

## Finding 2 (low): a partial with the same id but no reference dropped the reference
Valid. DevelopSettings::merged (crates/develop/src/lib.rs) now keeps the photo's reference when the partial has no reference and its id equals the photo's current id; a different id still drops it. Preset interpolation (presets.rs) got the same rule. That line turns out to be redundant, because apply_partial always ends in merged. It is harmless and left in so the branch stays one commit without a force-push.
Test: develop tests::an_id_only_partial_for_the_same_profile_keeps_its_reference (merge and presets at 1.0, 0.7 and 0.3; a different id drops it and the old id doesn't bring it back). Fails without the merged change (lib.rs:868).

## Checks
Run, all passing: cargo fmt --check (develop, engine); cargo clippy -p lightcraft-develop -p lightcraft-engine --lib --tests -D warnings; lightcraft-develop lib tests (106); lightcraft-engine lib tests filtered look_profiles (93), sidecar (229), preset (163, 1 ignored), sync (123); cargo check --target wasm32-unknown-unknown for develop and engine (passes; its warnings are in untouched files: preview/pool.rs, engine face_download.rs and devices.rs). RUST_TEST_THREADS=2.
Revert runs: engine test failed with the sidecar fix reverted; develop test failed with the merged fix reverted.
Not run: the full engine suite, cargo xtask ci, ui-egui tests, DNG export and conversion end to end.

## Replies
PRRT_kwDOU1ac_M7JIRaO: Fixed. merged now keeps the photo's reference when a partial names the same id without a reference, and still drops it for a different id. A develop test covers merge and preset amounts.
REVIEW: Fixed the save over an existing sidecar. A kept unresolved reference now counts as known, so the fresh crs:Look (name, group, UUID, amount) replaces the file's. Placeholders without a reference keep the file's Look. A new engine test saves over a different unresolved Look and reads it back. The doc comments and the xmp-interop sentence are updated.

## Follow-ups
- crates/develop/src/presets.rs: the same-id branch added to the profile reference rule in interpolate_object is redundant with merged and could be removed in a later tidy.
