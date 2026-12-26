# Review of claude/7019-d1, last commit c99371b5eaef2c0b39f83f74e6a3bc2b85910fbb (PR #7019), against its parent 0f52347b9

Verdict: NOT CLEAN

Both review findings are settled for the case they describe: a save over a sidecar that names a DIFFERENT unresolved profile now replaces it, and an id-only partial for the photo's own profile keeps its reference. But the sidecar fix owns crs:Look for every kept reference, including the SAME profile the file already names. That drops the file's other crs:Look members on a plain slider or rating save. Before this commit those members stayed.

## Findings

1. (P2, regression) A save of a photo that keeps the file's own unresolved profile cuts that file's crs:Look down to name, group, UUID and amount.
   Where: crates/engine/src/sidecar.rs:1897 (profile_reference_known now returns true for d.profile.unresolved().is_some()), then crates/engine/src/sidecar.rs:1200-1201 (look_reference_replaced returns true as soon as the fresh packet has a Look), so sidecar_contents (sidecar.rs:1290-1295) keeps crs:Look in the owned list. The pinned craft-metadata merge (craft-libs ef61dfcc, crates/metadata/src/xmp_merge.rs, module doc lines 8-9) removes an owned top-level property whole and writes it from the fresh packet. The fresh Look comes from with_look (sidecar.rs:1078-1105) and carries only Name, Amount, UUID and Group.
   Scenario: a sidecar holds lc:settings with an imported profile id and a full crs:Look for profile A, with crs:Parameters (tables and switches), SupportsAmount, SupportsMonochrome, SupportsOutputReferred, Copyright and so on. This happens when the other application, which has the profile, re-saves a LightCraft sidecar: it keeps lc:settings and writes its full Look. The photo is read in a library without A: resolved_develop's NotImported arm (sidecar.rs:528-535) gives it unresolved A. The user changes a slider or a rating, and auto-write or Save Metadata to File saves over the file. Before c99371b5, known was false and the whole Look stayed. Now the merged file has a bare Look: Parameters, the Supports* flags and Copyright are gone. LightCraft's own re-read only needs name, group and UUID, so LightCraft still finds A. But a reader without the profile installed can render the look only from the embedded Parameters, and that reader loses it. The profile author's Copyright text is lost for everyone. The loss is silent and permanent: the members cannot be rebuilt from anything LightCraft keeps.
   The new test (tests/look_profiles.rs, a_save_over_a_sidecar_replaces_another_unresolved_reference) writes its A sidecar with with_look, so the file has no extra members. It also only switches to a different profile B, so it cannot see this.
   Fix (app side, no craft-libs change): replace the existing Look only when it names a different profile. In look_reference_replaced (sidecar.rs:1200), before the early return for a fresh packet with its own Look, compare the two references: same UUID (case-insensitive) when both have one, otherwise the same normalized name and group (profile_refs::norm). Return true only when they differ.
   When they name the same profile, return false. sidecar_contents (sidecar.rs:1292) then takes crs:Look out of the owned list, and the merge copies the file's Look byte for byte with all its members.
   When the amount differs (old look_ref amount vs the fresh one, both in percent), update only the Amount in the existing text before the merge, in sidecar_contents between the read and merge_xmp (sidecar.rs:1288-1296). A small helper rewrites the crs:Amount attribute, or the <crs:Amount> element, of the Look's own rdf:Description, not one inside crs:Parameters, and adds the attribute when it is absent. Then merge with crs:Look not owned. If the Amount cannot be located safely, fall back to today's replace.
   Test: in the new engine test, write the A sidecar with extra members (a crs:Parameters struct and crs:Copyright). Save with A kept, once after a rating change and once after an amount change. Assert that Parameters and Copyright are still on disk and the amount follows the settings. Keep the existing switch-to-B half, which must still replace.

## Nits
- docs/xmp-interop.md:600: "Settings that keep the reference write it, replacing the one in the file" describes the lossy rule above. After the fix it should say a Look naming the same profile is kept with its amount updated. The line is also over the file's wrap width.
- crates/develop/src/presets.rs:417: the author says the same-id branch is redundant with merged, because apply_partial ends in merged. It is harmless; their follow-up note is fair.
- With no UUID, ProfileReference::id (crates/develop/src/settings.rs:688-690) is the name alone, so "same id" in merged (crates/develop/src/lib.rs:161) does not mean the same group. The rule keeps the photo's own reference, so nothing is mixed. No change needed.

## Replies and PR text
- PRRT_kwDOU1ac_M7JIRaO reply: true. merged and interpolation keep the reference for the same id and drop it for another id, and the develop test covers both.
- REVIEW reply: true for a different profile. It omits that the same profile's Look is now also replaced and loses its other members (finding 1).
- The author gave no corrected PR text. Their statement that whats-new.md is right once fixed holds. "Every packet writer names the profile from the settings" is now true for saves over a file.

## Out-of-scope follow-ups
- Same loss on main for a resolved imported profile: look_reference_replaced (sidecar.rs:1212 on main, `was.is_some_and(|id| id.starts_with("lut:"))`) replaces a file's full Look for profile A with a bare one when the photo's imported profile is A. Scenario: the other application re-saves a sidecar of a photo on imported XMP profile A with its full Look, then a rating save in LightCraft. The same same-profile check fixes both.

## Checks
Run: read the diff, its callers (save_sidecar, sidecar_contents, look_reference_replaced, resolved_develop, with_look, sidecar_look, merged, interpolate_object), the pinned craft-metadata xmp_merge.rs, the reviews and the author's report. Checked the commit for CRLF (none), scratch files (none) and other vendors' names in new prose (none).
Not run: no build, no tests, no fmt, clippy or wasm check. Reading settled every question: the merge's whole-property ownership is documented and implemented in craft-metadata, and the author reports those checks green. I did not run the revert checks the author reports.
