Reviewed: b2d74b1476e7190a31441104833a2f7a10979fa4
Verdict: NOT CLEAN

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

Root cause
(Added in a second pass at the same head, b2d74b1476e7190a31441104833a2f7a10979fa4. I worked out each cause before reading the author's report or the review above. This pass changes the verdict to NOT CLEAN because of finding R1.)

Fix 1: the settings keep the reference (ad88d7ecf, settings.rs Profile.reference, sidecar.rs resolved_develop NotImported). Cause: on main the photo's settings held only a placeholder id (lut:~…). The name, group and UUID survived only in the existing sidecar file, which profile_reference_known=false kept. So every other writer (export, a fresh sidecar, convert, virtual copy, sync, paste, preset) lost them. Storing the reference beside the id fixes that cause, not just a symptom. Profile::unresolved() keeps the invariant in one place, and a stale reference is never compared, serialized or written. To probe it I set the id directly (develop.profile refuses lut:~ ids, color.rs and sliders.rs set other ids, undo restores whole clones). I found no way to bring a stale reference back to life.

Fix 2: carrying a reference whole (9bb4c6aed, 0f52347b9, 0f8624e87, b2d74b147: develop/lib.rs:152 merged, develop/presets.rs:416 interpolate_object, engine/lib.rs:2847 Auto Sync delta, presets.rs PROFILE_CHOICE). Cause: deep_merge and json_delta work leaf by leaf, but a reference must change as one unit. The fix goes where the partial is consumed (merged, apply_partial), which is the cause for paste, sync, develop.merge and presets. The Auto Sync sender has to send the whole reference because json_delta emits only the changed leaves. The repo already handles other all-or-nothing values the same way (denoise_model, negative.measured, channel_mixer, crop). So this is the house pattern, not a one-caller patch. I tried the same fault by other paths: amount-only deltas, a reference:null partial, a reference without an id (it stays stale and harmless), the camera rule, and copy/paste extract_groups. None mixed two references. One note: the same-id rule is written twice, in merged and in interpolate_object, as a list kept in step by hand. Both forms agree today (checked at t below 0.5, at 0.5 and above, and with reference:null).

R1 (finding, NOT CLEAN): keeping the file's reference whole (37108b934, 7f40dc041: sidecar.rs:1233 look_kept, sidecar.rs:1318, sidecar/look_amount.rs) fixes a symptom. The reported fault: a save over the sidecar dropped the other app's members of crs:Look (crs:Parameters, crs:Copyright…), which a reader without the profile needs. The cause: ProfileReference (settings.rs:675, filled by profile_refs.rs:72 reference_of) keeps only the name, group and UUID, so sidecar_look (profile_refs.rs:48) can write only those. The fix leaves that cause alone. It treats one writer by editing the amount inside the old file's text, and every other path still hits the same fault:
- Fallback, a regression from main, probed: when with_look_amount can't edit the file's Look for certain (a DOCTYPE, a second crs:Look anywhere, an unusual Amount form), look_kept returns None. profile_reference_known (sidecar.rs:1928) is now true for a kept reference, so look_reference_replaced replaces the file's Look with the lossy one. Probe (a temporary test, not committed): an other-app sidecar naming Profile A with Parameters and Copyright, with "<!DOCTYPE x:xmpmeta>" before x:xmpmeta. parse_xmp reads it, and readMetadataFromFile gives the photo the reference. develop.merge amount 60, then save_sidecar. Result: save ok, but crs:Contrast2012 (Parameters) and "Pack A authors" (Copyright) are gone from the user's file. A second crs:Look nested in Parameters lost them the same way. A comment inside the Look kept them. On main the same photo has profile_reference_known=false, so the save leaves crs:Look out of the owned set and keeps the file's Look whole (I read this on main and did not run it). Another app's data in the user's sidecar is lost by code this PR adds.
- Other writers, not a regression (main wrote no Look at all): an exported original or DNG, a converted copy, a fresh sidecar after the old one is gone, and the sidecars of synced or pasted photos. All get the lossy reference, and the docs say "names the profile again as it came". In those files a reader without the profile gets a name and no parameters.
Fix at the cause: keep the Look's whole member set with the reference. That means the crs:Look struct as read (its properties, Parameters included), held in ProfileReference beside name, group and UUID. sidecar_look and with_look then write the members from the settings, so every writer gives the whole reference, and a save over the file needs neither look_kept nor the text-editing scanner. If that is too large for this PR, the smaller step is: when look_kept can't set the amount, keep the file's Look as main did (stale amount) instead of replacing it with fewer members.

Fix 3: control characters and empty parts (b2d74b147, ProfileReference::plain via serde from and reference_of). Cause: an id minted from a raw name doesn't match the name after a JSON or packet round trip. Normalising every input form to what the XMP writer reads back removes that cause. Nit 1 above (no test pins plain() in reference_of) still applies.

Fix 4: catalog format 34. This is a format rule, not a bug fix. The guards follow the existing mask-effects pattern.

Nit (new): Profile's hand-written Serialize and PartialEq (settings.rs:645, 655) list its fields by hand. A field added to Profile later would silently drop out of the JSON, the hash and saved libraries. Destructure Profile exhaustively in both (let Profile { id, amount, camera_local_tone, reference } = self) so the compiler catches a missed field.

Root-cause follow-up (not a finding: main behaves the same): a photo's kept reference, and a preset made from such a photo, are never resolved against the library. profile_refs::refresh and apply (profile_refs.rs:198, 158) resolve only a preset's profile.look, not profile.reference. Scenario: read a sidecar naming profile P, which isn't imported. Make preset Q from the photo, then import P. Q still names the placeholder id. Applying Q to a photo already on P moves it back to the placeholder, which renders with no profile. The cause is that a photo's reference and a preset's look are two shapes of one thing. Resolve both the same way, at refresh and at apply.

Checks in this pass: the probe above (cargo test -p lightcraft-engine --lib, filtered, RUST_TEST_THREADS=2; a temporary test, reverted). Not run: the same probe on main (read from code only), and nothing else beyond the checks listed above.
