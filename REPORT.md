Reviewed: 0f8624e874e575bcbcf3f5878ae2a87e51cd2454
Verdict: CLEAN

PR #7019 (issue #5771) reviewed as a whole at claude/7019-d5 against merge base bcd9a64a1 (upstream main), newest commits c99371b5e, 37108b934, 7f40dc041, 0f8624e87 read with most care.

Neighbour list (mine, made before the author's report)
- Profile.reference in develop settings: PartialEq, Serialize/Deserialize, hash64, is_unedited, stale reference after any id write.
- merged (paste, Sync, develop.merge), presets::apply_partial / interpolate_object (amount above and below half), Auto Sync delta, camera rule (without_profile, profile_left_out, the own-profile restore), Copy/Sync extract_groups.
- Virtual copies, snapshots, history and undo; preset made from a photo.
- Sidecar read (resolved_develop: NotImported, Imported later, BuiltIn), fresh sidecar, save over an existing sidecar (profile_reference_known, look_reference_replaced, the new look_kept / with_look_amount), legacy placeholder ids without a reference, other app's sidecar without our settings.
- Exported original/DNG packet (export/prepare.rs:410), converted copy (cmd/convert.rs:339).
- Catalog format 34: snapshot, log replay, needs_snapshot_for, deferred upgrade.
- Text forms of crs:Look: attribute, element, rdf:parseType Resource, other prefixes, default namespace, BOM, CRLF, nested crs:Parameters amount, DOCTYPE.
- Web/wasm (shared develop code), MCP/control develop.merge input.
The author's list covers the same paths; their only open one (extract_groups) is a fair follow-up.

Findings
None that block. Each review point is settled at its root:
- Bot P1 (save over sidecar keeps the old Look): profile_reference_known counts a kept reference as known (sidecar.rs:1928), so the fresh Look replaces another profile's; legacy placeholders keep the old path.
- Bot low / same-id partial: merged (develop/src/lib.rs:207-216) and interpolate_object (develop/src/presets.rs:319-325) keep the photo's reference for an id-only partial naming its own id.
- PRRT_kwDOU1ac_M7JK2E0: auto_sync_delta sends reference null when the active photo's reference went away (engine/src/lib.rs:2856-2861); "reference" added to PROFILE_CHOICE (engine/src/presets.rs:1073) so the camera rule does not let that null wipe a kept profile's reference. Ordinary cases unchanged: an amount alone stays leaf-wise; a profile switch to another id gives the same result as before (merged already removed the reference when the id differs).
- PRRT_kwDOU1ac_M7JK9p5: an amount-less Resource Look gets a first Amount member in the Look's own prefix with its whitespace (look_amount.rs:276-284); empty and non-Resource parse types go to the replace path.
Tests fail on half-right fixes: reverted PROFILE_CHOICE alone, only auto_sync_leaves_another_cameras_photo_its_reference fails; reverted the null arm and the Resource arm, auto_sync_carries_a_changed_profile_reference_whole, a_save_keeping_an_imported_profile_keeps_the_files_reference_whole, sets_the_references_own_amount_in_every_form and refuses_what_it_cannot_tell_for_sure fail (the c: prefix form and the indented form catch a fixed crs: prefix or a missing line break). Tests use their own Sessions and temp dirs; no shared globals.
Reply lines are true, with the nit below.

Nits
- docs/xmp-interop.md (Auto Sync sentence): "removed from the other selected photos with the same profile too" is true but incomplete. A changed reference forces the id into the delta (engine/src/lib.rs:2814-2817), so a reference removed with the id kept also moves other selected photos that fit onto the active photo's id. Suggest "the other selected photos take the active photo's profile without a reference".
- Reply to PRRT_kwDOU1ac_M7JK9p5 says "everything else in the file stays byte for byte"; the save still rewrites LightCraft's owned fields. Say "every other byte of the reference stays as it was".
- AGENTS.md rule 9 (SHOULD): crates/engine/src/sidecar/look_amount.rs is a namespace-aware XML element reader plus an XMP struct-member editor, which is reusable XMP code that fits craft-metadata beside xmp_merge. Fine to land here, but the PR should say why it departs from the SHOULD, or open a follow-up to move it.

Out-of-scope follow-ups
- Copy/Sync of a source whose reference was removed with its id kept leaves the target's reference (develop/src/presets.rs extract_groups). The author named it already; this only happens through develop.merge with reference null.
- References from develop.merge or preset JSON are not validated: a name with a newline or tab is written into the crs:Name attribute escaped only for & < > " (engine/src/sidecar.rs:1080). Attribute-value normalisation then reads it back with spaces, so a reference without a UUID gets another id on the next read (lut:~ name) and the photo moves to it. A control character such as NUL makes the sidecar unreadable. Fix: normalise or refuse control characters in ProfileReference when it is taken from JSON.

Checks run (RUST_TEST_THREADS=2, head 0f8624e87)
- cargo fmt --all --check: pass.
- cargo clippy -p lightcraft-engine -p lightcraft-develop -p lightcraft-catalog --lib --tests -D warnings: pass.
- cargo test -p lightcraft-develop --lib: 106 passed.
- cargo test -p lightcraft-catalog --lib format: 87 passed.
- cargo test -p lightcraft-engine --lib (look_profiles, look_amount, profile_refs, sidecar filters): 317 passed.
- Revert runs as above: each new test fails without its fix.
Not run: wasm check (wasm32 target not installed here), full engine suite, ui-egui/mcp/cli suites, integration tests, GPU tests, cargo xtask ci.
