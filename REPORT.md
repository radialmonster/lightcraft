Reviewed: b2d74b1476e7190a31441104833a2f7a10979fa4
Verdict: CLEAN

PR #7019 (issue #5771) reviewed as a whole at claude/7019-d6 against merge base bcd9a64a1 (upstream main). The newest commit (b2d74b147) was read with care.

Neighbour list (made before reading the author's report)
- Settings value: Profile PartialEq, the custom Serialize, hash64 (render and preview cache keys), is_unedited, history and snapshot dedupe, virtual copies, reset.
- Carry paths: merged (develop.merge, paste, sync), presets::apply_partial / interpolate_object at amounts below 0.5, 0.5 and above, extract_groups (copy/paste), the Auto Sync delta and its two callers (commit, and the Auto WB preview in sync_same.rs:124), the camera rule (fit_profile, profile_left_out, without_profile).
- Storage: catalog rows, history, snapshots and log replay (format 34 guards), presets in preferences, lc:settings in sidecars, the web worker JSON.
- Sidecar write: sidecar_look, with_look, profile_reference_known, sidecar_contents with look_kept and look_amount, export original/DNG and convert (sidecar_packet_of).
- Sidecar read: resolved_develop NotImported, reference_of, merge_develop, Synchronize Folder, Read Metadata from File.
- Older libraries: format 33 placeholder ids with no reference (the legacy keep rule).
The author's list covers these too. Not on it: hash64 and is_unedited (fine: only unresolved() is serialized and compared), and look_kept on resolved imported profiles (see the regression list).

Regression pass (inputs whose result differs from main)
- auto_sync_delta: a profile id change now carries "reference": null. merged and interpolate_object read null as no reference, and the camera rule strips it (PROFILE_CHOICE). The result on main-era settings is unchanged. Intended.
- merged / interpolate_object, PROFILE_CHOICE, profile_reference_known, sidecar_look, Profile Serialize/PartialEq (same field order, same JSON and hash): no difference without a reference. Intended.
- resolved_develop NotImported: when the sidecar's lc:settings already hold the placeholder id, main returned the settings as they were. Now it adds the reference, so a first read after upgrading changes the photo (edited stamp, develop: true) once. Intended: this is how the reference gets kept.
- sidecar_contents/look_kept: on main, a save of a resolved imported profile replaced the file's crs:Look with ours. Now a file Look naming the same profile (by UUID, else name and group) is kept, and only its amount is edited in place. Intended by commit 37108b934 and stated in docs/xmp-interop.md.
- Catalog: settings with an unresolved reference need a format 34 snapshot. A stale reference does not (tested). Intended.

Newest commit
- Thread PRRT_kwDOU1ac_M7JL_dY: settled at the root. Any absent reference goes as null whenever id or reference is in the delta, and the amount-only path is untouched. With the old match restored, auto_sync_sends_a_missing_reference_of_the_active_photo fails (I ran this). The reply line is true.
- Control characters: plain() runs on every JSON read (serde from) and in reference_of, so both sides compute the same id. The reply line is true.
- Architecture finding left as is: after the clear, the stored settings are byte-identical to legacy settings (the test asserts this). The reply is true for the case it pins, where the file names the profile the kept id was minted from.

Findings: none blocking.

Nits
1. Test gap. crates/engine/src/profile_refs.rs:42 (reference_of applies plain): I removed plain() there and every look_profiles test still passed. The scenario: another app's sidecar names the profile in element form with a tab or line break in crs:Name and no UUID. Without plain, the id is minted from the raw name, and a catalog reopen (serde from -> plain) changes the name, so unresolved() goes None and the reference is lost silently. The code is right today. Pin it with a read of an element-form <crs:Name> holding a tab, followed by a JSON round trip of the settings.
2. docs/xmp-interop.md (the "A reference removed with its id kept ... reading it back gives it again beside the same id" sentence) and the reply to the architecture finding: this holds only when the file's Look is the profile the kept id names. Scenario: set reference A by develop.merge without saving, while the file names B, then clear and save. The file keeps B, and Read Metadata moves the photo to B. The sentence should say "when the file names that profile". The fix belongs to follow-up 1 below.

Out-of-scope follow-ups
1. A legacy placeholder id saved over a sidecar naming another profile keeps that Look, and a read moves the photo. Files: crates/engine/src/sidecar.rs profile_reference_known / sidecar_contents (same on main, sidecar.rs:1892 on main). Keep the file's Look only when reference_of(file Look).id() equals the settings' id. The PR's test a_save_over_a_sidecar_replaces_another_unresolved_reference (look_profiles.rs:1922-1927) currently pins the keep. The author lists this too.
2. Copy/paste and manual Sync of a source with a placeholder id and no reference leave a same-id target its own reference (crates/develop/src/presets.rs extract_groups). The author lists this too.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --check -p lightcraft-engine -p lightcraft-develop -p lightcraft-catalog: pass.
- cargo clippy -p lightcraft-develop -p lightcraft-engine -p lightcraft-catalog --all-targets -D warnings: pass.
- cargo test -p lightcraft-develop --lib: 106 pass.
- engine lib filtered: look_profiles:: (98), look_amount (2), profile_refs (6), auto_sync (38): all pass.
- catalog lib filtered: profile_reference, op_variants_are_versioned, mask_effects (4): pass.
- Revert checks: the old Auto Sync match fails the new test. reference_of without plain passes everything (nit 1).
- Hygiene: no CRLF, no scratch files, no other vendors' names in new prose (only XMP namespace URIs).

Checks not run
- The wasm check (wasm32 target not installed here).
- Full engine, ui-egui, mcp and cli suites; integration tests; GPU; cargo xtask ci --quick.
- Windows/macOS legs.
