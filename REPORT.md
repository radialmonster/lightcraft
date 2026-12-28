# Report 7019-w1 (pull request #7019, issue #5771)

Branch claude/7019-w1, head db70555806bd4a3fbe4abbb312fa5b661c525045, base (PR head) eb0f392e228d26a46c85836c6039946265b9e128.
One commit, no merge of main. The catalog-format thread (PRRT_kwDOU1ac_M7Jf9YK) is not part of this step: untouched.

## Finding: saved UUID ignored when a Look has the same name and group (sidecar.rs:707)
Confirmed with a failing test first: photo with unresolved reference Profile W / Pack W, UUID A, amount 60; its sidecar's
crs:Look names W by name and group only; save over it (the save keeps the file's Look, asserted); import a profile W
with UUID B; Read Metadata from File put the photo on B (lut:pack-w-otheruuid-profile-w), losing A.

## Root cause
Symptom: the read picks B. Why: resolved_develop called profile_refs::resolve with the file's crs:Look alone
(sidecar.rs:703 at head). Why alone: the settings' reference (lc:settings, the one LightCraft wrote) was only consulted
in the NotImported arm, i.e. AFTER the lookup had already decided; resolve itself already excludes a profile whose UUID
differs from the reference's (profile_refs.rs:139-150), but it never saw A. So the one decision at fault is the order:
the two references of the same profile were reconciled after the lookup instead of before.
Other symptoms of the same cause: a profile with UUID A installed under another name (renamed) was not found from such a
file (by-name lookup on W found nothing or another W); both are fixed by the same change. The save side
(look_reference_replaced, sidecar.rs:1505) already resolves the settings' fresh Look, which carries A, so it was not
affected and needs no change.
Fix: resolved_develop computes `kept` (the settings' unresolved reference when same_profile with the file's Look) once,
before the lookup; the file's Look is looked up with kept's UUID when the file has none; the NotImported arm reuses the
same `kept` instead of a second same_profile test. One rule, one place; no flag or retry added. A UUID is only lent to a
Look naming the same profile (another profile chosen in the other app is still looked up as written).

## Neighbour list
- resolved_develop callers: merge_develop <- merge_into: import, Read Metadata from File, Synchronize Folder, folder read,
  embedded XMP; CLI, control channel, MCP through the same commands: changed (all share the one function).
- look_reference_replaced (save over): not affected, resolves the fresh Look that already has the UUID.
- profile_refs::resolve / same_profile / presets apply/refresh: not changed; presets have no settings reference.
- Other platforms: plain Rust, no cfg-specific code; grep of resolved_develop/resolve( found no cfg(windows/macos/wasm) uses.
- Undo/redo, copy/paste, sync, virtual copy: write settings, don't read crs:Look: not affected.

## Inputs whose result differs from the PR head
Only when the settings' reference has a UUID, the file's Look names the same profile without one, and a library profile
matches by name: a same-name profile with another UUID is no longer taken (the finding); a profile with that UUID under
another name is now found. Same-name .cube profiles (no UUID) are matched as before.

## Tests
New: tests/look_profiles.rs a_same_named_profile_with_another_uuid_doesnt_take_the_saved_reference (save over, read twice
with B installed, then the profile with UUID A found, then the other app choosing Profile V gets V).
- Reverted sidecar.rs to eb0f392e2: fails ("0: not the other profile", B's id).
- Half-right (UUID lent without the same_profile filter): fails ("the profile the other app chose").

## Checks (rustc 1.101.0 stable, RUST_TEST_THREADS=2)
- cargo test -p lightcraft-engine --lib -- look_profiles sidecar profile_refs: 341 passed.
- cargo fmt --check -p lightcraft-engine: clean.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: clean (only workspace-manifest notices).
Not run: wasm check (engine-only logic, no cfg), desktop/ui-egui/mcp/cli suites, Windows/macOS.

## Replies
PRRT_kwDOU1ac_M7Jf9aF: The read now reconciles the file's Look with the settings' reference of the same profile before the lookup, so a Look without a UUID is looked up with the saved UUID A and a same-name profile with UUID B is excluded; a new test saves over such a sidecar, installs B, and reads twice.
PRRT_kwDOU1ac_M7Jf9YK: (not part of this step; catalog format version left as it is.)

## Pull request text
Add one sentence to the body's description of the read: "When the sidecar's profile reference names the same profile as
the saved settings but without a UUID, it is looked up with the saved UUID, so another profile with the same name and
group is not chosen." What's New: unchanged.

## New issues
None found.
