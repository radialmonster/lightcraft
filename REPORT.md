# PR #7019 (fix/issue-5771), round d6

Branch claude/7019-d6, head b2d74b147, base 0f8624e874e575bcbcf3f5878ae2a87e51cd2454 (claude/7019-d5) plus one commit. No merge of main.

## 1. PRRT_kwDOU1ac_M7JL_dY (Auto Sync, active photo without a reference)
Valid, confirmed by a test that failed. auto_sync_delta (crates/engine/src/lib.rs, profile fix-up) dropped the reference key when the active photo had none before or after (the (None, None) arm), so the delta was an id alone, which `merged` reads as an older ID-only preset: a selected photo with the same id kept its reference R while the active photo had none. Now any absent reference goes as `"reference": null` whenever the profile (id or reference) is in the delta; the amount-only path is unchanged.
Checked: a built-in or imported profile id with null gives the same result as before (merged already removed the reference when the id changes, and an imported id never has an unresolved reference); the camera rule strips "reference" with the profile (PROFILE_CHOICE, d5), so a photo keeping its own profile keeps its reference; old placeholder ids without a reference now take the same no-reference state on every selected photo; paste/preset partials don't go through this function and keep their rule; the Auto WB preview (sync_same.rs) uses the same delta.

## 2. Architecture finding (clear not durable over an existing sidecar)
Confirmed by a test: develop.merge {"profile":{"reference":null}} keeps id lut:~X; Save Metadata over a sidecar naming X keeps the file's Look; Read Metadata gives the reference back. Changed nothing, because the settings can't tell the two apart: after the clear the stored settings are byte for byte the settings from before references were kept ({id: "lut:~X"} without a reference; the test asserts this), and every format-33 row upgrades to exactly that. Telling them apart needs a persisted tombstone in every copy of the settings (catalog rows, history, snapshots, presets, lc:settings), i.e. another settings format. It is also not wrong in substance: the kept id is minted from that reference (ProfileReference::id), so the restore gives back the profile the id still names and never moves the photo. A clear that means "not this profile" is choosing another profile; the test shows that lasts across save and read (the file's Look is removed, the photo stays on lc.vivid).

## 3. Control characters in references from JSON
Rule: normalise, as the shared XMP writer does with characters XML refuses. ProfileReference now deserialises through ProfileReferenceJson: each control character (and U+FFFE/U+FFFF) is a space, the strings are trimmed, and an empty group or UUID is none (ProfileReference::plain). That is what a packet written from it reads back (attribute normalisation turns tabs and line breaks into spaces, the writer trims and skips empty members), so develop.merge, presets and stored settings all hold a reference that round-trips. reference_of (sidecar read) uses the same plain(). A reference whose id was sent computed from the raw name no longer matches it and stands for nothing (the legacy state), never a file that reads back as another id or not at all.

## 4. Docs
docs/xmp-interop.md: the Auto Sync sentence now says the other photos take the active photo's profile with its reference, or without one when it has none; added what a reference removed with its id kept does, and the control-character rule; re-wrapped the over-long line.

## Neighbour list
- auto_sync_delta callers: Auto Sync commit (lib.rs), own_auto_wb preview (sync_same.rs:124): changed (same delta).
- merged (develop/src/lib.rs) and presets::interpolate_object: not affected, both take an explicit null as "no reference".
- Camera rule (presets.rs without_profile / profile_left_out): covered, "reference" is in PROFILE_CHOICE.
- Copy/paste and Sync (extract_groups): not affected (no delta); d5 follow-up stands.
- ProfileReference deserialisation: catalog rows (format 34), history/snapshots, presets, develop.merge (CLI/control/MCP), lc:settings in sidecars: changed (all through serde).
- Sidecar read (reference_of): changed to the same rule. Sidecar write (with_look, sidecar_look): not affected, gets plain strings.
- Web/wasm: shared develop code, wasm check run.
- Undo/redo, photo switch: settings values only, no new state.

## Tests (RUST_TEST_THREADS=2)
- auto_sync_sends_a_missing_reference_of_the_active_photo (new): fails with the old (None, None) arm.
- a_reference_with_control_characters_reads_back_as_written (new): fails with normalisation reverted. Half-right versions tried: without trim (failed: group read back trimmed), without the empty-UUID filter (failed: Some("") vs None), keeping NUL/U+0001 (fails at the JSON assertion). 
- a_removed_reference_with_its_id_kept_reads_back_as_the_same_profile (new): pins the settled behaviour of item 2; passes before and after (no code change for it).

## Checks
Run, passing: cargo fmt --check (engine, develop); cargo clippy -p lightcraft-develop -p lightcraft-engine --lib --tests -D warnings; cargo test -p lightcraft-develop --lib (106); cargo test -p lightcraft-engine --lib filtered look_profiles::, look_amount, profile_refs, sidecar, presets, auto_sync (401 passed, 1 ignored); cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-develop.
Not run: full engine lib suite, catalog/ui-egui/mcp/cli suites, integration tests, GPU tests, cargo xtask ci --quick.

## Follow-ups
- Pre-existing (base did the same): settings with another placeholder id and no reference (develop.merge {"profile":{"id":"lut:~other"}}) saved over a sidecar naming B keep B's Look, and Read Metadata moves the photo to B (sidecar.rs profile_reference_known / sidecar_contents; resolved_develop set_unresolved). Settings can tell this apart: keep the file's Look only when its reference's id() equals the settings' id. The PR's own test a_save_over_a_sidecar_replaces_another_unresolved_reference asserts the keep for exactly this case.
- d5: Copy/paste and manual Sync (develop/src/presets.rs extract_groups) send no reference key for a source without one.

## Replies
PRRT_kwDOU1ac_M7JL_dY: Fixed: whenever the profile is in the Auto Sync delta, an absent reference of the active photo now goes as `null`, so a selected photo with the same id doesn't keep a reference the active photo lacks; the amount-only path is unchanged, and a regression test covers it.
REVIEW: Finding 2 is confirmed and left as is on purpose: a reference removed with its id kept leaves settings identical to those from before references were kept (the only case where the file's reference is all that names the profile), so no rule on the settings can tell them apart without another settings format; the restore gives back the profile the kept id was minted from, and a clear by choosing another profile lasts across save and read, both pinned by a test.

## PR body
- "Under Auto Sync, when the active photo's profile changes, the other selected photos take it with its reference, or with none when the active photo has none."
- "A profile reference taken from JSON (develop.merge, a preset) has each control character as a space and is trimmed, so a sidecar written from it reads back as the same reference."
- "A reference removed with its id kept is stored as settings from before references were kept, so a save over an existing sidecar keeps the file's reference and reading it back restores it beside the same id; choosing another profile removes it for good."
- AGENTS rule 9: "crates/engine/src/sidecar/look_amount.rs edits one member of an XMP struct in place; it lands here because only this fix uses it and craft-libs has no in-place struct editor yet, and it can move to craft-metadata beside xmp_merge in its own PR."
