# Report 7019-c1

Branch claude/7019-c1, head 9bb4c6aedf150478bd865b950bfe4aab96ea8015, base ad88d7ecfcfc304b5c9ca01382858afc4975bda0 (PR #7019 head). One commit.

Root cause: `DevelopSettings::merged` takes a partial profile reference as the whole reference, but `Session::auto_sync_delta` (crates/engine/src/lib.rs) built its delta leaf by leaf. A new UUID on the active photo reached the other selected photos as `reference: {"uuid": ...}`, which deserialized with an empty name, so `sidecar_look`/`with_look` named no profile. Looked once for other producers of leaf deltas: `json_delta` has only this caller (Auto Sync and Sync Same both go through `auto_sync_delta`); Sync/paste/presets send whole profile JSON.

What changed:
- crates/engine/src/lib.rs: in `auto_sync_delta`, when the profile delta names an id or a reference, the active photo's whole reference is sent (or none when it has none). Amount-only and local-tone-only deltas stay leaf-wise.
- docs/whats-new.md: the retention claim is limited to sidecars that hold LightCraft settings (a sidecar naming a profile without them does not keep it yet); auto-synced photos added to the list.

Test: tests::look_profiles::auto_sync_carries_a_changed_profile_reference_whole. Two demo photos name the same unresolved reference ("Soft"/"Pack"/uuid aa); with Auto Sync on, `develop.merge` gives the active photo uuid bb; the other photo must get the whole new reference and still name "Soft" in its packet; an amount-only change keeps the other photo's own reference. Fails without the fix (reverted: "the synced photo takes the active photo's reference whole" assertion), passes with it.

Checks run: cargo fmt (no changes), cargo clippy -p lightcraft-engine --all-targets -D warnings (clean), cargo test -p lightcraft-engine --lib filtered to look_profiles/auto_sync/sync (209 passed). Not run: full engine lib suite, develop crate tests (unchanged), wasm check (engine-only change), cargo xtask ci.

Follow-ups: none found.

Reply lines:
PRRT_kwDOU1ac_M7JFr3j: Fixed. Auto Sync now sends the active photo's whole profile reference (or none) whenever the profile's id or reference changed; an amount alone stays leaf-wise. A test syncs a new UUID under the same name between two photos and checks the other photo keeps a named reference. auto_sync_delta was the only place building leaf deltas of the settings.
PRRT_kwDOU1ac_M7JFr3p: Fixed. The What's New line now says only sidecars that hold LightCraft settings keep the reference; a sidecar naming a profile without them doesn't yet.

Body changes (add to the PR body):
- Under what changed: "Auto Sync sends a changed profile reference whole (the active photo's reference, or none), never only the leaves that changed; an amount alone stays per photo."
- Under tests: "auto_sync_carries_a_changed_profile_reference_whole: Auto Sync of a new UUID under the same profile name."
- Under limits: "A sidecar that names a profile but holds no LightCraft settings does not keep the reference yet."
