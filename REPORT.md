# 6977-d7 report

Branch claude/6977-d7, head 80b50d715ded7ee826f0cf7bd024ea77d9a89da8, base 72cbbeb4b8e7d5ae787c48d9c9762f798b109f9a (claude/6977-d6, the PR head),
one commit on top. No merge of main (PR merge base 47d9fef1).

## Root causes
1. Thread PRRT_kwDOU1ac_M7JNutW (valid). write_profile_copy (crates/engine/src/cmd/lut_profiles.rs) checked a name
   was free, then published with safe_file::write_atomic, which ends with a replacing rename. Two sessions of a
   library opened without its lock could pick the same name and the second replaced the first's copy. Deeper
   cause: the check and the publish were separate steps; the catalog crate already has a no-replace publisher
   (write_new_group / write_new_group_durable: hard link, else exclusive create + rename over our own placeholder;
   a single file on a volume without file ids goes through publish_unidentified). Used it (durable, as write_atomic
   was), and AlreadyExists moves on to the next name. No new unsafe code or dependency. write_new_unique was not
   used: on Windows it refuses volumes without file ids.
2. Architecture finding "durable preset without its Look" (valid, worse than main). On the merge base, preset.import
   stopped at look_profiles::add's failed save_prefs before any preset was added (read from 47d9fef1:
   `add(...)?` with `s.save_prefs()?` inside), so a reopen had neither profile nor preset. At 72cbbeb4 the preset is
   added, persist writes presets.json (succeeds) while prefs.json fails; after an exit the reopened library has the
   preset carrying the resolved profile id of a Look prefs.json never got, and applies it (test below fails at the
   head without the fix: the reopened preset still names the id). Root: a preset stores its profile reference
   (UUID, name, group) plus the id that reference resolved to, and the id was trusted at open, while everywhere
   else (every import, delete, rename) it is resolved again against the profiles there are. Fix: the library open
   runs profile_refs::refresh after the profiles and presets are loaded, as profile favourites/recent are already
   filtered against the loaded profiles there. Way taken and why: no new state, the batch is never cut short
   (#5769), and it covers every way a stale id reaches disk (this one, the pre-existing profile.import refresh path
   on main, an older version, a crash, prefs.json blocked or unreadable at open). Rejected: holding presets.json
   until prefs.json lands (a flag plus waits; with prefs.json blocked at open it would lose every unrelated preset
   edit at close) and failing the presets that name a Look whose save failed (cuts the batch). Not changed: with an
   OLDER version of the Look on disk the preset resolves to that version by UUID, as a preset imported alone would;
   its file never names a version, only the profile. presets.json itself is rewritten with the next preset-list
   change, not at open (refresh runs before the "as read" state is taken).
3. Architecture finding "uncertain copies forgotten" (valid). save_prefs took replaced_copies and
   remove_unnamed_copies dropped the Unsure ones. remove_unnamed_copies now returns the Unsure copies and both
   callers (save_prefs after a landed save; remove_copies_after_prefs_save for never-saved copies) put them back in
   replaced_copies, so the next save of the open session tries them again. A copy that can't be removed (I/O error)
   is still dropped, as before.
Nit 1 of report-6977-d6-review done: Use::Unsure carries its reason; a copy whose own metadata can't be read says
"kept: it can't be read (<path>: <error>)", one kept because a named file can't be read says so with that error.
Nits 2 and 3 not done (not small: nit 2 needs same-volume case-folding logic; nit 3 is harmless).

## Neighbour list
- write_profile_copy callers: XMP Look (look_profiles::write_copy), .cube (lut_profiles import), .dcp
  (dcp_profiles::import_files): changed, all through the one writer.
- Volumes: hard links (link), no hard links (exclusive create + rename), no file ids (publish_unidentified, hard
  link or exclusive create + write in place): covered, tested with the catalog's fault injection.
  Windows: same code path as tested; not run on Windows.
- Temp files: write_temp in the Profiles folder, removed by handle; test checks none is left.
- Planted link at the free name: pre-check still skips any entry; hard_link/create_new never follow one.
- Same-text re-import (write_copy returns the existing copy, no write): not affected.
- remove_luts (profile.deleteImported/deleteGroup, desktop toast copies_left): changed text of Unsure rows only.
- profile.deleteCamera: not affected (follow-up from the review stays).
- remove_unnamed_copies / replaced_copies / unsaved_copies / prefs_unread / unlocked library: changed as above;
  unlocked libraries still never remove (unchanged).
- Library open, presets.json, prefs.json damaged or unreadable at open (no profiles: ids dropped in memory, the
  references stay and resolve again once the profiles are back), library switch (open runs per library), web/wasm
  (same open path; wasm check ok), MCP/CLI/control (same commands): covered by the open-time refresh.
- Sidecars: resolve their own Look reference separately (sidecar.rs), not affected.
- Undo/redo: preset import and profile import are not undoable steps; not affected.
- profile_refs::refresh: now skips presets without profile.look before cloning their settings (apply returned
  None for them anyway), so the open-time pass is cheap on a large preset list.

## Tests (all fail with their fix reverted; run, RUST_TEST_THREADS=2)
- cmd::lut_profiles::tests::a_copy_never_replaces_a_file_that_took_its_name_meanwhile: a cfg(test) hook plants a
  file at the name just found free; .xmp/.cube/.dcp × hard links / no hard links / no file ids. Reverted to
  write_atomic: fails. Half-right "no-replace publish but no retry on AlreadyExists": fails.
- tests::look_profiles::a_preset_saved_without_its_profile_applies_no_profile_the_library_lacks: prefs blocked,
  preset.import of Look + preset, presets.json saved, exit, reopen: the preset names no missing profile; reimport
  resolves it; saved together and reopened, it keeps it. Without the open refresh: fails. Half-right "strip every
  id at open": fails (last assertion).
- tests::look_profiles::a_replaced_copy_without_a_file_id_goes_when_its_length_differs (extended): the Unsure copy
  goes at the next save once its identity can be read. Without the re-listing: fails.
- tests::look_profiles::an_uncertain_copy_no_save_named_is_tried_again_by_the_next_save: never-saved Unsure copy
  while prefs fail, then a landed save removes it. Half-right "re-list only in save_prefs": fails.
Merge base run: not built; the merge-base behaviour of point 2 is from reading 47d9fef1.

## Regression pass (inputs whose result differs from 72cbbeb4)
- write_profile_copy: only when a name is taken between the free check and the publish (now next name, was
  replaced). A hard-link failure other than AlreadyExists falls back to exclusive create (same result as before).
- Library open: a preset whose stored profile id differs from what its reference resolves to against the loaded
  profiles now applies the resolved one (none when the profile is missing). Equal to what the next import or delete
  in that session already did. Libraries opened with unreadable prefs: imported-profile ids dropped in memory
  until the prefs can be read (main kept ids of profiles the session didn't have; applying them did nothing).
- Cleanup: Unsure copies are retried at later saves (intended); deletion rows of unreadable metadata name the read
  error instead of "can't be told apart" (nit 1).
Every difference is intended by the issue, the thread or the findings.

## Checks
Run: cargo fmt --all --check (ok); cargo clippy -p lightcraft-engine -p lightcraft-catalog --lib --tests -- -D
warnings (ok); engine lib filtered look_profiles|lut_profiles|dcp|preset_import|persist|profile_refs: 240 passed;
engine lib filtered preset|open_library|sidecar: 390 passed, 1 ignored (pre-existing); catalog lib safe_file: 26
passed; mcp lib filtered not_saved|import: 6 passed; cargo check --target wasm32-unknown-unknown -p
lightcraft-engine: ok (warnings only in untouched files); ui-egui lib filtered preset_import: 10 passed.
Not run: full engine/catalog/mcp suites, cargo xtask ci, clippy for mcp/ui-egui (unchanged crates), Windows and
macOS runs, a build of the merge base.

## Thread reply (PRRT_kwDOU1ac_M7JNutW)
Fixed: the shared copy writer now publishes without replacing anything (a hard link, or an exclusive create where the volume has no hard links or no file ids, from the catalog's write_new_group_durable) and takes the next free name when another writer took the chosen one meanwhile; this covers XMP, .cube and .dcp copies. A test plants a file at the chosen name just before publication on all three volume kinds.

REVIEW: Both architecture findings are fixed: a library now resolves each preset's profile reference again when it opens, so a preset saved while the preferences could not be never applies a profile the library lacks (the batch is still imported whole), and a copy that a save could not tell apart stays listed and is tried again by the next save.

## PR body: sentences for the final state
"Each copy is published without replacing anything, so a copy that another session of the same library writes at the same moment keeps its contents; the second takes the next free name."
"A preset names its profile by UUID, name and group; when a library opens, that reference is resolved again against the profiles its preferences hold, so a preset saved while the preferences couldn't be never applies a profile the library doesn't have, and it picks the profile up again once it is imported."
"A replaced copy that can't be told apart from a file a profile uses stays and is tried again with the next save of the preferences while the library is open."

## Follow-ups
- profile.deleteCamera deletes a .dcp copy before its save and without checking other entries
  (crates/engine/src/cmd/dcp_profiles.rs fn delete; the bot's outside-diff note; pre-existing).
- .cube and .dcp copies are not recorded in unsaved_copies (lut_profiles.rs import, dcp_profiles.rs import_files).
- Volumes without file ids or unlocked libraries: same-length replaced copies can accumulate up to the 1000-name
  limit (review nit 2).
- A copy that can't be removed (I/O error) after a save is dropped from the lists and left in Profiles.
