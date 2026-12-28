Reviewed: db70555806bd4a3fbe4abbb312fa5b661c525045
Verdict: CLEAN

Review of pull request #7019 at claude/7019-w1: the one commit db7055580 on the reviewed head eb0f392e2, against thread
PRRT_kwDOU1ac_M7Jf9aF (sidecar.rs:707, saved UUID ignored when the file's Look has the same name and group).
The catalog-format thread PRRT_kwDOU1ac_M7Jf9YK is out of this step and not judged.

Root cause
The read resolved the file's crs:Look on its own (sidecar.rs:703 at eb0f392e2) and consulted the settings' unresolved
reference, which carries UUID A, only in the NotImported arm, after the lookup had already picked a same-name profile B.
The commit computes the same-profile settings reference (`kept`) once before the lookup and lends its UUID to a Look that
has none, so profile_refs::resolve (profile_refs.rs:139) excludes B by its existing "another UUID is another profile"
rule and finds A even when renamed; that removes the ordering fault itself, not the symptom, and the NotImported arm
reuses the same `kept`, so there is one rule in one place (no flag, retry or per-caller check).

Neighbour list (own, before the author's)
- resolved_develop is the single path for import, Read Metadata from File, Synchronize Folder, folder read, embedded
  XMP, and the CLI/control/MCP commands that reach them: all get the change together.
- Save over a sidecar (look_reference_replaced): resolves the settings' own Look, which already has the UUID: unaffected.
- profile_refs::resolve/same_profile/presets apply/refresh: unchanged.
- Profile::unresolved (develop/settings.rs:648): when A is found, id changes, so the kept reference drops out as intended.
- No cfg(windows/macos/wasm) code involved (plain Rust in engine).

Regression pass (eb0f392e2 -> db7055580)
- Settings unresolved ref with UUID, file Look same name+group without UUID, B (other UUID) installed: was B, now stays
  unresolved on A at the settings' amount (the finding; intended).
- Same, profile with UUID A installed under another name: was not found / B, now A (intended, same cause).
- Same-name .cube profile without UUID: still matched by name, as before (resolve's other_uuid needs a UUID on both).
- Settings ref without UUID, or file Look already with a UUID, or file naming another profile (Profile V): unchanged;
  NotImported arm is logically identical to the old match (kept == old guard).
- File Look naming the same profile with another group or no group: same_profile is false, so as before (looked up as
  written). Not changed by this commit.

Findings
None.

Notes
- `lookup.to_mut()` clones the Look before checking it is an object; look_ref always yields an object, so harmless.
- The test's comment says "Profile A" while the profile is named "Profile W"; wording only.

New issues
None found.

Reply text check
PRRT_kwDOU1ac_M7Jf9aF reply in the author's report is true of the code: sidecar.rs:692-702 lends the saved UUID before
resolve; the new test saves over such a sidecar, installs B, reads twice, then finds A renamed and V when the file
names V.

Checks (rustc 1.101.0 stable, RUST_TEST_THREADS=2)
- cargo fmt --check -p lightcraft-engine: clean.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: clean (workspace-manifest notices only).
- cargo test -p lightcraft-engine --lib -- look_profiles sidecar profile_refs: 341 passed.
- New test with sidecar.rs reverted to eb0f392e2: fails at look_profiles.rs:3937 ("0: not the other profile").
Not run: wasm check (no shared/cfg code changed), other crates' suites, Windows/macOS.
