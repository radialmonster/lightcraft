Reviewed: 80b50d715ded7ee826f0cf7bd024ea77d9a89da8
Verdict: CLEAN

PR #6977 (issue #5769) as a whole at claude/6977-d7 against merge base 47d9fef1 with upstream main. Commits up to
72cbbeb4 were reviewed CLEAN in report-6977-d6-review; I rechecked their regression list against the diff. The newest
commit 80b50d71 (it answers thread PRRT_kwDOU1ac_M7JNutW and the two architecture findings) got a full read.

Neighbour list (made before reading the author's report)
- write_profile_copy callers: XMP Look (look_profiles::write_copy), .cube import, .dcp import_files; same-text dedupe
  that returns an existing copy.
- Publisher: safe_file::write_new_group_durable, single file: hard link; publish_new_by_rename (exclusive placeholder,
  then rename); publish_unidentified (Windows volume without file ids: hard link or write_in_place); temp-file cleanup;
  the Windows stale-length reopen (#6782); wasm build (no on-disk Profiles).
- A name taken between the free check and publication: a file, a link, a folder; the 1000-name limit.
- Library open (open_stores, used by folder and in-memory/web opens): order of prefs, lut/dcp profile registration,
  presets.json, favourites filtering, the "as read" PresetsSaved state; prefs.json missing vs unreadable (blocked);
  trusted() refusing ids; older presets.json files.
- Writers of preset profile ids: preset import (profile_refs::apply), refresh after import/delete/rename,
  preset.update (replaces settings, drops profile.look), apply-preset / camera rule (PROFILE_CHOICE).
- Readers of presets.json outside the open: web LIBRARY_FILES list and import/files.rs name checks only.
- replaced_copies / unsaved_copies: save_prefs, remove_copies_after_prefs_save, persist retry, close/switch, unlocked
  library (LibraryLock InUse vs can't-lock), prefs_unread, remove_luts (deleteImported/deleteGroup) text.
- A path kept in replaced_copies whose name is reused later (delayed cleanup on something reused).
The author's list covers these; nothing missing with a real scenario.

Regression pass (inputs whose result differs from main, whole diff)
- profile.import / preset.import with a failing prefs save: Err on main, now Ok with every row plus notSaved
  (intended). mask.importEffects: same answer as main.
- preset.import: one save after the batch; skipped when nothing changed.
- Re-import of a changed Look: main overwrote the copy; now a new free name, old copy removed after the next landed
  save while the lock is held, unless a profile names it (intended). Same text: no write (same result).
- Any copy whose name is taken in Profiles, before the look or (new) between look and publish: main replaced it; now
  the next name (intended, thread X2 and PRRT_kwDOU1ac_M7JNutW).
- deleteImported / deleteGroup: a copy another profile names (also by alias) kept; uncertain ones kept and listed in
  failed; rows for unreadable metadata now name the read error (intended, nit 1 of the last review).
- command_batch / cli run: imported + notSaved counts as failed (intended).
- Import toast: save error said apart, cleared when a save lands (intended).
- Library open: a user preset whose stored profile id differs from what its profile.look resolves to against the
  loaded profiles now gets the resolved one (none if missing, our basic profile for the other app's six basics).
  main kept the stored id. Intended (architecture finding). Presets without profile.look (including any updated
  with preset.update, which drops the reference) and built-ins are not touched. With prefs.json unreadable at open
  every Look id is dropped in memory and, after the next preset-list change, in presets.json; the reference and its
  amount stay, so the next open with readable prefs gets them back. Not a loss.
- Uncertain (Unsure) replaced copies: main never had them; at 72cbbeb4 forgotten after one save; now retried at each
  later landed save (intended).

Points of the newest commit, checked
1. No-replace publish: hard_link and create_new both give AlreadyExists for a file, link or folder at the name; the
   loop moves on; other errors are the file's failed row as before; temp removed by handle (test counts entries).
   Durable as write_atomic was. Reply line is true for XMP, .cube and .dcp.
2. Open-time refresh: runs after prefs, profile registration and presets.json, before PresetsSaved::state_of, so
   presets.json isn't rewritten at open. Reply line is true; the batch is still imported whole.
3. Unsure retry: both callers re-list what remove_unnamed_copies returns; no duplicates (save_prefs takes the list
   first; never_saved and saved are disjoint). A re-listed path whose name is later reused by a new copy is named by
   the profile that wrote it (path match first), so it is kept: the delayed cleanup can't remove a newer file. Removal
   still only with the lock held, which LibraryLock gives only when no other process holds it.

Findings
None.

Nits
1. crates/engine/src/cmd/lut_profiles.rs:1087 and :1160 (profile.deleteImported / deleteGroup descriptions) still
   say a kept copy is one that "can't be told apart"; a row can now also say its metadata can't be read.
2. An Unsure copy that stays Unsure (a named file in a folder that can't be entered, or same-length copies on a
   volume without file ids) keeps replaced_copies non-empty, so every later landed prefs save reads the metadata of
   every named file plus each listed copy. Prefs saves are per prefs-changing command, not per slider; small, but on
   a network volume with many profiles it is a few stats per such command on the UI thread.
3. a_copy_never_replaces_a_file_that_took_its_name_meanwhile covers "no file ids" only with hard links working; the
   write_in_place branch (no ids and no hard links) is not exercised by it.

Out-of-scope follow-ups (as the author lists): profile.deleteCamera removes a .dcp before its save
(crates/engine/src/cmd/dcp_profiles.rs fn delete, pre-existing on main); .cube/.dcp copies not in unsaved_copies.

Checks run (worktree at 80b50d71, RUST_TEST_THREADS default and 2)
- cargo test -p lightcraft-engine --lib look_profiles lut_profiles: 110 passed.
- RUST_TEST_THREADS=2, filters preset open_library profile_refs dcp look_profiles lut_profiles: 311 passed, 1 ignored.
- Reverted refresh at open: a_preset_saved_without_its_profile_applies_no_profile_the_library_lacks fails. Reverted
  to write_atomic: a_copy_never_replaces_a_file_that_took_its_name_meanwhile fails. Unsure list dropped instead of
  re-listed: an_uncertain_copy_no_save_named_is_tried_again_by_the_next_save and
  a_replaced_copy_without_a_file_id_goes_when_its_length_differs fail.
- cargo fmt --all --check: ok. cargo clippy -p lightcraft-engine -p lightcraft-catalog --lib --tests -D warnings: ok.
Not run: mcp and ui-egui tests (crates unchanged by the newest commit), wasm check, cargo xtask ci, Windows/macOS,
a build of the merge base.
