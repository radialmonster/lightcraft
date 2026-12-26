Review of claude/5771-fix at 6b22293b0 (one commit, Fixes #5771), base upstream/main c652b3c11.

Verdict: NOT CLEAN

Findings, most severe first

1. No catalog format bump for a new develop-settings field (crates/catalog/src/journal.rs:113-116, VERSION 33 at :203).
   The rule says to bump VERSION and add a row when a serialized develop-settings field is added that an older build
   would silently drop. Profile.reference (crates/develop/src/settings.rs:622) is that kind of field. Scenario: a
   library written by this branch is opened by a format-33 build. It reads the library, drops profile.reference
   without a warning, and writes it back at the next compaction or close. The photos keep lut:~<uuid> with no
   reference. From then on fresh packets name nothing again and profile_refs::refresh can never resolve them: the
   bug this change fixes comes back for good. Fix: VERSION 34 with a row (`Profile.reference`, develop settings),
   as row 33 did for mask effects. If an open PR takes 34, use the next free number.

2. A stale reference stays in the settings after another profile is chosen, and it counts in equality, the hash and
   what files reveal. develop.profile sets only id and amount (crates/engine/src/cmd/develop.rs:1283-1284). So does the
   profile panel (crates/ui-egui/src/panels/profiles.rs:432), and a preset or paste merges profile keys one by one.
   Probe (a throwaway test, not committed): read a sidecar naming a profile this library doesn't have, then choose
   Color on an otherwise default photo. The reference is still in the settings, Photo::is_edited() is true and
   DevelopSettings::is_unedited() is false. With the reference cleared, is_unedited() is true. So the photo stays
   marked as edited (badge, Edited filters, auto versions), and hash64 differs from that of identical settings. A
   preset made from the photo writes the stale reference into its file. The packet's lc:settings, in sidecars and in
   exported originals and DNGs (export/prepare.rs:408-409; lc:settings is written for every metadata policy), still
   names the profile's name, group and UUID although the photo doesn't use it. docs/xmp-interop.md (new text) says
   "Choosing another profile drops the reference", which is not what happens. Fix it at the root: keep the invariant
   in one place, so a reference never outlives its id. For example, clear profile.reference whenever
   profile.unresolved() is None in the commit path every edit goes through (Session::develop_op, where fit_profile
   is already applied), and in apply_partial.

3. Undo, and anything else that brings back settings saved before the import, restores the unresolved id while the
   profile is in the library. resolve_photos (crates/engine/src/profile_refs.rs:251-272) rewrites photos with a
   system op that adds no undo step. Every undo entry, history step, version and snapshot made before still holds
   lut:~<uuid>. Probe: read such a sidecar, change Exposure, import the profile (the photo takes lut:their-...), then
   Undo. The photo is back on lut:~feedface... and renders without the profile. It stays so until another profile is
   imported, deleted or renamed. The same happens with a version or snapshot made before the import. The deeper
   cause is that the change mints a placeholder id and then rewrites every holder of it, and only the catalog's
   current settings are reached. Fix: resolve on use. Where the id is looked up (render profile lookup,
   sidecar_look, profile_fits), resolve Profile::unresolved() against the imported profiles, as sidecar_look already
   does for writing. Then undo, versions, snapshots, presets and copies all work without rewriting photos, and
   resolve_photos is not needed.

4. Binding a photo automatically to a profile found by name alone can't be undone, and it drops the reference
   (profile_refs.rs:258-259 and found() at :241-245). resolve() falls back to the first profile of that name when the
   group differs (:142-143), and a reference with a UUID binds by name to a profile without one, such as a .cube.
   Scenario with two profiles of one name: photos reference "Soft" from "Pack B" with no UUID, and the user imports
   "Pack A", which also has a "Soft". Every such photo is silently given Pack A's profile. There is no undo step, and
   the reference is cleared, so importing Pack B later can't correct it. The next sidecar save replaces crs:Look with
   Pack A's. Before this change, that took an explicit Read Metadata from File per photo. Fix: bind automatically
   only on a UUID match or an exact name and group match. Otherwise keep the reference (finding 3's resolve-on-use
   would keep it anyway).

Nits
- profile_refs.rs:265-270: one apply_system (one journal record, one log line on failure) per photo. An import that
  resolves thousands of photos at once writes thousands of records inside the import command. One Op::Batch would do.
- PR text and What's New say the photos use the profile "at once". That holds until an undo (finding 3).
- The test asserts exact values chosen in the test (name, group, UUID, 70 amount). They are the fixture's own inputs
  echoed back, so this is acceptable.

Out-of-scope follow-ups
- Deleting an imported profile leaves photos on lut:<id> with no reference. Fresh packets then drop the profile's name
  (main crates/engine/src/profile_refs.rs:43 sidecar_look finds nothing; sidecar.rs Session::profile_reference_known).
  Scenario: delete a profile in use, then export an original: no crs:Look. The deletion could keep a reference.
- Another app's sidecar without lc:settings that names a profile this library doesn't have seems to keep nothing in
  the settings: resolved_develop handles only DevelopPatch::Full (main crates/engine/src/sidecar.rs:512). An exported
  original or a virtual copy of such a photo then names no profile. Worth checking against #5771's scope.

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-develop -p lightcraft-engine --all-targets -- -D warnings: clean.
- cargo test --lib -p lightcraft-develop -p lightcraft-engine at RUST_TEST_THREADS=2: all pass (the engine count
  included my temporary probe, which was then removed).
- The new test with the non-test changes reverted: fails at "a fresh sidecar" (look_profiles.rs:1803), as claimed.
- cargo xtask wasm: passes.
- Probes for findings 2 and 3: a temporary test, not committed; output as described above.
Not run: engine, mcp and cli integration tests; ui-egui tests; cargo xtask ci or ci --quick; layers, assets and parity
checks. Open PRs on storytold/lightcraft were not searched for format-number clashes.
Hygiene: no CRLF, no scratch files, no other vendors' names in new prose; the commit message matches the diff.
