# 6977-w1 report (PR #6977, fix lane)

Branch claude/6977-w1, head d7c52dd6b, base b006b8b92cc85e92d335faad9ec2fbba7a4211e7 (the PR head) plus one commit. No merge of main.

## Finding (thread PRRT_kwDOU1ac_M7Jf86u, lut_profiles.rs:440): holds
Confirmed with a failing test first: on b006b8b92 the new test failed at its first check. The new Look's copy was
`Profiles/legacy-copy-name-b-look-b5a94033e41a5ecf.xmp`, the same path the legacy entry names.

## Root cause
- Symptom: a Look saved by an earlier version, with its copy missing, reads another Look's table with its own settings after a reopen.
- Why: the other Look's import found that path NotFound and published its copy there (write_profile_copy, lut_profiles.rs:445).
- Why: copy_name (lut_profiles.rs:420) spelled new names `<stem>-<hash16>.<ext>`. An earlier version's name is
  `<copy stem>.<ext>`, where the stem uses [a-z0-9-] (plus `_` for device names; upstream/main look_profiles.rs:322,
  lut_profiles.rs:657, dcp_profiles.rs:157). Any profile name can give a stem that ends in `-` + 16 hex digits
  ("b look <16 hex>"), so the two name spaces overlapped. The byte comparison only protects a copy that is present.
- Decision in the code: the separator `-`, which legacy stems also contain. The same cause produces the same problem
  for `.cube` and `.dcp` copies, because one function writes all three. The one change fixes all of them.
- Fix: `<stem>.<hash16>.<ext>`. Legacy stems never contain `.` (well_formed, lut_profiles.rs:344; slug, presets.rs:166),
  so by construction the two name spaces can't overlap. No check was added. Names from earlier PR heads were never
  released, so they need no migration.

## Neighbour list
- Callers of copy_name / write_profile_copy: `.cube` (lut_profiles.rs:717), XMP Look (look_profiles.rs:334), `.dcp`
  (dcp_profiles.rs:160): changed, through the one function.
- Windows device names: windows_device_name checks the part before the first `.`. That part is the copy stem, which
  copy_stem already makes safe, so this is not affected. a_copy_stem_is_never_a_windows_device_name and the dcp test
  a_copy_never_takes_a_windows_device_name pass.
- prefs.json stores full paths, and reopen, delete, restore and tidying all use those paths: not affected.
- Long ids (copy_stem's `<start>-<hash>` stem): still a stem without `.`, so not affected.
- No cfg(windows), cfg(target_os = "macos") or cfg(target_arch = "wasm32") code references copy_name (checked with grep).

## What changed
- crates/engine/src/cmd/lut_profiles.rs: copy_name format is now `{stem}.{hash}.{ext}`; doc comments updated; the unit
  test now expects the `pack.` prefix.
- crates/engine/src/tests/look_profiles.rs: new test a_new_copy_never_takes_the_name_of_a_missing_legacy_copy. It saves
  a legacy prefs entry that points at a missing `<stem>-<hash>.xmp`, imports the Look with the shorter stem, and reopens.
  It checks that the old Look keeps its settings and has no table, and that the new Look keeps its own table.
- docs/xmp-interop.md: the spelling is now `<slug>.<hash>.xmp`, with the reason.

## Tests and checks
- The new test fails on b006b8b92 (I ran it) and passes with the fix.
- Half-right versions I considered: a `_` separator, rejected because legacy device-name stems end in `_`, so the names
  aren't clearly kept apart. Fixing only the XMP path isn't possible, because one function writes all three kinds.
  The test checks relations (the new path differs from the legacy path; the old Look's table is missing after the
  reopen), not one chosen spelling.
- cargo test -p lightcraft-engine --lib -- look_profiles lut_profiles dcp (RUST_TEST_THREADS=2): 146 passed.
- cargo fmt --check (engine): clean. cargo +stable clippy -p lightcraft-engine --all-targets -- -D warnings with rustc 1.101.0: clean.
- Not run: the wasm check (this image has no wasm32 target), the mcp and ui-egui suites (no change there), and full ci.

## Reply to the thread
Fixed. New copies are now named `<stem>.<hash>.<ext>`. Earlier versions only ever wrote `<copy stem>.<ext>`, and a stem
never contains a `.`, so a new name can never equal a legacy copy's name, whether that copy is present or missing. A new
test saves a legacy entry whose missing copy is `<stem>-<hash>.xmp`, then imports the Look with that stem and hash. After
a reopen, it checks that the old Look has its own settings and no table.

## PR text change
Replace "named after its content: `<slug>-<hash>.xmp`" with "named after its content: `<slug>.<hash>.xmp` (a `.` before
the hash, which no name an earlier version gave a copy contains)". What's New is unchanged, because it gives no spelling.

## New issues
None found.
