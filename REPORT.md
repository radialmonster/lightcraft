Review of claude/5771-r2 at f0e107f88 (one commit, Fixes #5771), base upstream/main 47d9fef1b. The review before is
claude/report-5771-review; the PR text is in claude/report-5771-r2.

Verdict: NOT CLEAN

The earlier findings are settled as the r2 report says. Format 34 uses the same guards as 33. A stale reference no
longer counts in equality, hash64, is_unedited or JSON. The import-time rewrite and name-only binding are gone. One
new finding remains, in a path the PR says it fixes.

Findings, most severe first

1. A carried profile group mixes two references, and the photo it lands on can lose its reference.
   Where: crates/develop/src/lib.rs:140-144 (DevelopSettings::merged -> presets::deep_merge, presets.rs:240), the
   field at crates/develop/src/settings.rs:621.
   Cause: merged() deep-merges the partial into the target's JSON, and `profile.reference` is an object, so it is
   merged key by key. The incoming name replaces the target's, but the target's own group and UUID stay when the
   incoming reference has none. The result is a reference that belongs to neither photo.
   Scenario, from a throwaway engine probe that was not committed: photo A's sidecar names {name "Soft"}. Photo B's
   sidecar names {name "Warm", group "Pack T", uuid "aa11"}. Neither profile is in the library, so both photos keep
   their reference. Select both with A active and run develop.sync. B ends on id lut:~soft with unresolved() None,
   and sidecar_look gives None. The merged reference {Soft, Pack T, aa11} gives id lut:~aa11, so it is treated as
   stale. Every fresh packet for B now names no profile: this is the #5771 bug, in the "synced or pasted photo" case
   the PR and What's New say is fixed.
   Variant, from a develop probe that was not committed: if B's reference has a group and no UUID, the merged
   reference {Soft, group Pack T} does count. Every packet then writes crs:Look with name Soft and group Pack T, a
   pairing that never existed. An exact name and group match finds nothing, or another app binds it to the wrong
   pack.
   Paste, a preset applied at 100% (apply_partial -> merged) and a preset applied at a partial amount onto such a
   photo give the same results; the partial-amount probe also lost B's reference.
   Root-cause fix: treat the reference as one value. A merge should replace it whole, as merged() already does for
   enhance.denoise_model at lib.rs:147-151. Better still, whenever a partial's profile group names an id, take that
   group's reference, or none if it has none, instead of merging leaves. Add a test that syncs or pastes between two
   photos that each have their own reference.

Nits
- docs/whats-new.md and docs/xmp-interop.md:604-607 say synced and pasted photos name the profile again. That is not
  true when the target photo has its own reference (finding 1).
- A stale reference stays in memory and counts again if the id ever comes back, for example develop.profile
  {"id":"lut:~x"} over the control channel or MCP, or a merge naming that id. After a reload it is gone, so the same
  steps behave differently before and after a restart. This is harmless while the id comes from the reference, but
  clearing the reference on a write to id, inside Profile, would keep memory and disk the same.
- Profile::unresolved() builds a String (ProfileReference::id) on every call, including inside PartialEq. That
  happens only when a reference is present, so it is negligible.

Checked and found fine
- Catalog format step: VERSION 34 is the next number after main's 33, and no change on main since the base touches
  these files. Open-time upgrade, the requires_upgrade scan of snapshots and replayed log records, needs_snapshot_for
  and the journaling refusal behave like format 33. any_settings covers AddPhoto, SetDevelop, SetVersions, SetHistory,
  PushHistory and Batch. A format-33 build refuses a format-34 library as Newer, untouched, so for a library shared
  between two installs the old one refuses instead of dropping data, as with every bump. A stale reference does not
  count toward an upgrade (settings_have_profile_reference uses unresolved()).
- Sidecars shared between versions: a format-33 build reading lc:settings drops the reference but keeps crs:Look, and
  its own resolved_develop rebuilds the same lut:~ id. Its save keeps the existing crs:Look
  (profile_reference_known), so nothing is lost through an older build's sidecar.
- Equality and hashes: the hand-written Serialize keeps the derived field order and the camera_local_tone skip, so
  JSON and hash64 of settings without a reference are unchanged. That means no cache or preview invalidation for
  existing photos. Equality and hash64 agree on stale references.
- resolved_develop's NotImported branch matches main for amount handling (an unresolved id is never a fixed-amount
  profile).
- Does it still fix the issue as asked? Yes for a fresh sidecar, an exported original or DNG, a virtual copy, sync,
  paste or a preset onto a photo with no reference of its own, and a preset at a partial amount (probed). Not for
  finding 1. I could not read the issue text itself: the GitHub API for storytold/lightcraft is not reachable from
  this session. The scope was judged from the PR text and the earlier review.

Out-of-scope follow-ups (already listed by the PR, confirmed)
- Resolve on use: virtual copies and synced photos have no sidecar of their own to read again, so after the profile
  is imported they keep rendering without it until the profile is chosen by hand.
- Deleting an imported profile in use drops its name from fresh packets (profile_refs.rs sidecar_look on main).

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-develop -p lightcraft-catalog -p lightcraft-engine --all-targets -- -D warnings: clean.
- cargo test --lib at RUST_TEST_THREADS=2: develop 104 passed; catalog 600 passed, 3 ignored; engine 4131 passed,
  12 ignored.
- Reverted runs, each failing as the PR says. Develop test with Profile's PartialEq/Serialize using the raw field:
  fails at lib.rs:805. Catalog test with the guard stubbed: fails at tests_format_version.rs:1040. Engine test with
  the sidecar_look change reverted: fails at look_profiles.rs:1803.
- Probes for finding 1 (develop merged/apply_partial, engine develop.sync): throwaway, removed, output as above.
- cargo xtask wasm: passes, after adding the wasm32 target, which this container lacked. Its only warning is in
  ui-egui, which this change does not touch.
Not run: cargo xtask ci or ci --quick; layers, assets, parity and roots; the engine, mcp and cli integration tests;
the ui-egui tests; Windows and macOS. Open PRs on storytold/lightcraft were not searched for another format 34.
Hygiene: no CRLF, no scratch files, no other vendors' names in added lines. The commit message matches the diff.
