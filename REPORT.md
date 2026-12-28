Reviewed: d7c52dd6be850fb905f2c543521bb0bc5ea31310
Verdict: CLEAN

Review of PR #6977, one commit d7c52dd6b on b006b8b92 (head reviewed CLEAN before), against thread
PRRT_kwDOU1ac_M7Jf86u of 2026-12-28 (lut_profiles.rs:440, new copy names could equal a missing legacy copy's name).

## Neighbour list (mine, before the author's report)
- copy_name has one caller, write_profile_copy (lut_profiles.rs:439), used by the .cube, XMP Look and .dcp imports.
- Names earlier versions wrote: main look_profiles.rs:323 `<copy_stem>.xmp`, lut_profiles.rs:657 `<stem>.cube`,
  dcp_profiles.rs:157 `<copy>.dcp`; the first .cube/.dcp versions (4a490db26, 897256524) `<id minus prefix>.<ext>`.
  Ids come from presets::slug or mint_id and pass well_formed: [a-z0-9-] only, plus a trailing `_` for device names.
  None of them has a `.` in the stem.
- Code that reads meaning from a copy's file name: none (no file_stem / hex / split of copy names; prefs.json keeps
  full paths). file_stem in cube_files/dcp import reads source files only, not copies.
- Windows device names: windows_device_name looks before the first `.`, which is the copy stem; copy_stem already adds
  `_` there. Case-insensitive volumes: the name is still lower-case ASCII. Length unchanged (`.` for `-`).
- Docs: xmp-interop.md updated; no other doc spells the old `<slug>-<hash>` form.
Same places as the author's list; nothing missing.

## Regression pass (this commit)
Only change in behaviour: the name of every new content-named copy, `<stem>-<hash>.<ext>` -> `<stem>.<hash>.<ext>`.
Content-named copies were never released, so no library holds the old spelling. Legacy copies, reopen, delete,
restore and tidying go by the paths in prefs.json and are unchanged. Inputs whose result differs from b006b8b92: only
an import whose stem + hash equals a legacy stem, which is the intended fix.

## Root cause
The fault came from two name spaces that overlapped: legacy copy names `<stem>.<ext>` (stem may end in `-` + 16 hex)
and new names `<stem>-<hash>.<ext>`, so a new copy could be published at a missing legacy copy's path. The commit
removes the overlap itself with a separator legacy stems can never contain (well_formed and slug allow only
[a-z0-9-] and the device `_`), not with a check at one caller, and it covers .cube, XMP and .dcp through the one
function. I tried other paths (long-id hashed stems, device-name stems, older-release names with `-<n>`): none can
hold a `.`, so none can meet a new name.

## Findings
None.

## Reply text check
The reply ("a stem never contains a `.`", new names can never equal a legacy name, the test's steps) is true of the
code and the test. Strictly, the first .cube/.dcp versions named copies `<id minus prefix>.<ext>` without the device
`_`; that is also dot-free, so the claim holds.

## Notes
- The test checks a relation (the new path differs from the legacy one; the old Look has no table after a reopen); it
  would also pass with any other separator legacy stems lack, which is fine.

## New issues
None.

## Checks
- cargo test -p lightcraft-engine --lib -- look_profiles lut_profiles dcp, RUST_TEST_THREADS=2: 146 passed.
- Reverted the separator to `-`: a_new_copy_never_takes_the_name_of_a_missing_legacy_copy fails (look_profiles.rs:522).
- cargo fmt -p lightcraft-engine --check: clean.
- cargo +stable clippy -p lightcraft-engine --all-targets -- -D warnings, rustc 1.101.0: clean (only a cargo manifest warning).
- Not run: wasm check (no target here; no cfg'd code touches copy_name), mcp/ui-egui suites (unchanged), full ci.
