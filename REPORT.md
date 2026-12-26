Report: 5771-r2

Branch: claude/5771-r2
Head: f0e107f88 (one commit)
Base: 47d9fef1b (upstream/main)
Replaces claude/5771-fix (6b22293b0); settles the review in claude/report-5771-review.

Findings, how each was settled

1. Catalog format. Settled. VERSION 34 (the next free number on main, which is at 33) with a row for
   `Profile.reference` (develop settings). It uses the same guards as format 33 (mask effects): a library left
   behind format 34 refuses to journal a change that carries a reference, and an older snapshot or log that already
   holds one needs a successful upgrade before it opens. The module docs, `needs_snapshot_for` and
   docs/catalog-persistence.md say so. Open PRs on storytold/lightcraft were not searched for another 34: the GitHub
   API for that repository can't be reached from this session.

2. Stale reference. Settled, with the rule in one place: the `Profile` type. `reference` is now private. It is set
   only through `Profile::set_unresolved` (which sets the id with it) and read only through `Profile::unresolved()`
   (only beside the id it gives). `PartialEq` and `Serialize` for Profile use `unresolved()`. Any write to `id`
   (develop.profile, the profile panel, a preset, paste or merge, sidecar resolution) leaves the reference with no
   effect: equal settings compare equal, hash64 matches, is_unedited() is true again, and no catalog record, preset
   file or lc:settings packet names it. No commit path has to clear it, and a path added later can't forget to.
   The redundant clears in sidecar.rs are gone. The docs now describe what happens.

3. Undo/versions restoring the placeholder id while the profile is in the library. Settled by removing the cause. The
   import-time rewrite (`resolve_photos`, a system op with no undo step) and the preset rewrite in
   `profile_refs::apply` are gone: nothing rewrites photos or presets any more. Behaviour after an import is as on main:
   the photo renders without the profile until a sidecar is read again. Now every fresh sidecar carries the reference,
   so that read finds it (the test checks this). Undo, versions and snapshots keep the reference, and the reference
   still counts.
   Why not resolve-on-use now: the reviewer's suggestion is right, but it goes beyond what the issue asks. It touches
   the render registry lookup (pipeline ImportedProfiles keyed by id), the camera-fit rule, profile_info,
   profile_is_missing, the profile menu's selection and sidecar_look. It also needs a strict key (UUID, or exact name
   and group), which the current id does not encode for UUID-less references. So it is listed openly as a follow-up.

4. Automatic name-only binding. Settled by the same removal: nothing binds automatically. The only resolution is an
   explicit Read Metadata from File, as on main.

Nits
- One apply_system per photo: gone with resolve_photos.
- "at once" in the PR text and What's New: removed. Both now say an import followed by a sidecar read finds it.
- Exact values in the test: kept. They are the fixture's own inputs echoed back, as the review accepted.

Root cause (unchanged)
resolved_develop turned an unresolved crs:Look into a placeholder id (lut:~<uuid>) and dropped the name, group and
UUID. Every packet writer goes through profile_refs::sidecar_look, which finds nothing for that id. The settings,
which every copy, preset, sync and export carries, had nowhere to keep the reference.

What changed
- develop: Profile gets a private `reference: Option<ProfileReference>` with `unresolved()`/`set_unresolved()`,
  hand-written PartialEq and Serialize (only the counting reference), and ProfileReference::id() (moved from
  sidecar.rs unresolved_id, same rule).
- engine: sidecar.rs resolved_develop keeps the reference via set_unresolved. profile_refs::sidecar_look writes it
  (name, group, UUID, the settings' amount) when the id is not a profile of the library. reference_of builds one from
  a crs:Look.
- catalog: format 34, as in finding 1.
- docs: xmp-interop.md, catalog-persistence.md, What's New.

Tests
- develop tests::a_profile_reference_never_outlives_its_id: a reference counts beside its id. After the id is written
  or merged to another profile, the settings equal defaults, hash alike, are unedited and their JSON doesn't name it.
  With Profile's PartialEq/Serialize reverted to the derived ones, it fails (lib.rs:805).
- catalog tests_format_version::profile_references_wait_for_a_durable_upgrade: a format-33 library behind the
  upgrade refuses to journal a reference, and a stale one is not counted. An older snapshot or log holding one needs
  the upgrade to open and keeps it after the upgrade. Fails with the guard stubbed out (tests_format_version.rs:1040).
  The existing version-sweep test now expects 34.
- engine tests::look_profiles::an_unresolved_profile_reference_is_written_everywhere_and_found_when_imported: checks
  the reference in a fresh sidecar, an exported original's XMP, a virtual copy, a synced photo and a preset. Another
  profile chosen writes none. Once the profile is imported, reading the fresh sidecar gives the photo the profile.
  Fails without the sidecar_look change at "a fresh sidecar" (look_profiles.rs:1803).
- engine a_local_tone_change_keeps_the_profile_kept: changed only to build Profiles field by field, because
  struct-update syntax can't be used with a private field. Its assertions are unchanged.

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-develop -p lightcraft-catalog -p lightcraft-engine --all-targets -- -D warnings: clean.
- cargo check --workspace --all-targets: clean.
- cargo test --lib at RUST_TEST_THREADS=2: develop 104 passed; catalog 600 passed, 3 ignored; engine 4131 passed,
  12 ignored.
- cargo xtask wasm: passes. Its warnings are all in files this change doesn't touch.
Not run: cargo xtask ci / ci --quick; layers, assets, parity, roots; integration tests of engine, mcp and cli;
ui-egui tests.

Follow-ups
- Resolve on use (review finding 3's proposal), so a profile imported later renders on the photos that name it,
  through undo, versions, snapshots and presets, without rewriting anything. Where: the lookups by profile id
  (pipeline/src/imported.rs ImportedProfiles::get, engine presets.rs profile_fits / profile_info / profile_is_missing,
  profile_refs.rs sidecar_look, the profile menu). Bind only on a UUID match, or an exact name and group match when
  the reference has no UUID. Scenario today: import the missing profile; the photo still renders without it until
  Read Metadata from File.
- Presets carrying a placeholder id and reference apply it as is. They don't pick up a profile imported later (same
  follow-up).
- Deleting an imported profile in use leaves photos on lut:<id> with no reference, so fresh packets drop its name
  (profile_refs.rs sidecar_look; sidecar.rs Session::profile_reference_known). Scenario: delete a profile in use,
  export an original: no crs:Look.
- A sidecar without lc:settings (another app's) that names a profile this library lacks keeps nothing: resolved_develop
  handles only DevelopPatch::Full (sidecar.rs:516). An exported original or virtual copy then names no profile.
- Photos read before this change have a placeholder id and no reference. Reading their sidecar again fills it in.

Draft PR

Title: Keep an unresolved imported-profile reference with the photo's settings

Body:
A sidecar can name an imported profile this library doesn't have. The photo then got a placeholder id, and only a
save over that same sidecar kept the reference. A fresh sidecar, an exported original or DNG, a converted copy, a
virtual copy, a synced or pasted photo and a preset made from it all dropped the profile's name, group and UUID.

The photo's settings now keep the reference beside the placeholder id, and every packet writer names the profile from
it, at the photo's amount, as it came. The reference belongs to the profile settings and counts only beside the id it
stands for. Once another profile is chosen it is not compared, saved, hashed or written, so it never marks a photo as
edited or shows up in a file. Libraries that keep a reference move to catalog format 34, with the same upgrade guards
as format 33, so an older version can't silently drop it.

Not in this PR: a profile imported later is not applied automatically. As before, the photo takes it when its sidecar
is read again, and every sidecar written now carries the reference. Applying it automatically needs every profile
lookup to resolve the reference on use, with strict matching (UUID, or exact name and group). That belongs in its own
change, so it is left as a follow-up, as are references lost when a profile in use is deleted and references in
sidecars without our own settings.

Tests: a develop test checks that a reference left behind by another profile changes no equality, hash, edited state
or JSON. A catalog test checks the format 34 upgrade guards. An engine test reads such a sidecar, deletes it, and
checks the reference in a fresh sidecar, an exported original, a virtual copy, a synced photo and a preset. It then
imports the profile and checks that reading the fresh sidecar finds it. Each fails without its part of the change.
fmt, clippy, the develop, catalog and engine lib tests, a workspace check and the wasm check pass. The integration
tests, the ui-egui tests and xtask ci were not run.

Fixes #5771
