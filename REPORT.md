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

Root cause
Done over the whole pull request (all ten commits from abbe8f20 to 80b50d71). I found each cause from the code before
reading the author's report or the review above. Then I tried to reach the same fault another way. No code changed.

1. Batch stopped partway (abbe8f20, 5f27f88d). Cause: look_profiles::add saved the preferences with `?` inside the
   profile step, so a failed save returned before the .dcp, preset and effect steps. Fix: add() no longer saves.
   profile.import and preset.import each save once at the end and put `notSaved` beside the rows. That removes the
   cause. Other paths tried: dcp_profiles::import_files has no save of its own (its only save_prefs is in delete,
   dcp_profiles.rs:204). mask_effect_files::add_found no longer saves. The desktop file.importProfiles runs the two
   commands one after the other, and each reports notSaved. mask.importEffects (mask_effect_files.rs:499-502) still
   returns an error after the effects are in the session. It has one step, so nothing is skipped, and main does the
   same. Follow-up below.
2. Reimported Look reopened with its old settings and the new colour table (abbe8f20, ad280bd5, 023c5954, 5f27f88d,
   83c3d6ba). Cause: the copy file was changed in place before the prefs.json entry that describes it was saved, so
   the two could not be committed together. Fix: every changed copy goes to a new file, and the old one is deleted
   only after a prefs save lands (look_profiles.rs write_copy; library.rs save_prefs and
   remove_copies_after_prefs_save). Because saved prefs only ever name a file that is never changed, prefs.json
   stays the one commit point. That removes the cause; it is not a guard at one caller. Other paths tried: no other
   code writes a Look copy. write_profile_copy is only called by XMP, .cube and .dcp import. .cube and .dcp copies are
   only written for newly minted ids, so they are never a changed version of a copy the prefs name. Rename, move and
   group changes only edit prefs. The lists replaced_copies and unsaved_copies are what deferred deletion needs, not
   lists kept in step by hand: each is filled at one point (the import's write) and emptied at one point (a landed
   save). The lock condition comes with a reason: a library opened without its lock may also be open in another
   process whose prefs name the old copy. Deleting safely there would need coordination between processes.
3. A replacement deleted a copy another profile names under an alias (cda46cd9, b5a9a7d1, 72cbbeb4, 80b50d71). Cause:
   whether a file was still in use was decided by comparing path strings. Fix: one place decides, NamedFiles::names
   (lut_profiles.rs ~916-950): the path first, then the file's identity on disk. An identity or metadata that can't be
   read keeps the file. It is used by every LUT/Look removal: the cleanup after a save, the immediate removal of a
   copy no save named, deleteImported and deleteGroup. That removes the cause. Other path tried:
   profile.deleteCamera (dcp_profiles.rs:189-199) deletes a .dcp copy by its own path without that check. Main does
   the same and this pull request doesn't touch it, so it is a follow-up (already listed above).
4. Prefs unreadable at open (cda46cd9, b5a9a7d1). Cause: the session cannot know which copies the prefs on disk name,
   and the copy writer replaced any file under the name it chose. Fix at the writer: a copy never takes a name that
   already exists (write_profile_copy). The prefs_unread flag only delays the "never saved" shortcut. It is needed
   because the prefs' contents cannot be known, and it can only delay a deletion, never cause one.
5. Two sessions writing the same copy name (80b50d71). Cause: the free name was checked, then written with a rename
   that replaces. Fix in the shared writer: publish without replacing (write_new_group_durable: a hard link, or an
   exclusive create) and take the next name on AlreadyExists. That covers all three kinds of copy. Other paths tried:
   save_prefs's write_atomic returns an error only when the rename itself fails (safe_file.rs replace_with; a
   directory sync error is ignored). So a save reported as failed never left the new prefs on disk, and the
   "never saved" shortcut can't delete a copy that the prefs on disk name.
6. An imported preset named a profile prefs.json never got (80b50d71). Cause: presets.json keeps the id its
   profile.look resolved to, and it is saved separately from prefs.json, so the stored id is a cache that can go
   stale. Fix: the reference is resolved again against the loaded profiles at open (library.rs after presets.json,
   profile_refs::refresh). This treats the stored id as derived data, which fits every order of saves and older
   files, so it removes the cause for presets that carry a reference. Other path tried: a preset with only an id
   (preset.create from a photo, or any preset after preset.update, which drops profile.look). Through it,
   a preset (or a photo's develop settings in the catalog) can still name an imported profile that prefs.json never
   got: import a profile whose save fails, create or update a preset with it, close, reopen. refresh skips it
   (profile_refs.rs:171, the same as apply() returning None). mint_id (lut_profiles.rs:690, look_profiles.rs:666)
   reuses the id for the next import with the same group and name. Main does the same: it also kept the profile in
   the session after a failed save. Preset creation, preset.update and catalog edits are not touched here. It is a
   follow-up, not a finding. The new comment at library.rs ~1363 says "a preset never applies a profile the library
   doesn't hold", which is true only for presets with a reference (nit).
7. Toast and batch runners (83c3d6ba, 2eeef514). The toast uses unsaved_seen and toast_once_saved, the mechanism main
   already uses for Edit In (menus/files.rs:311-371). result_not_saved extends main's list of result shapes with
   `imported` and the nested `profiles`. I checked every command result that carries notSaved: only map.rs results
   have it besides these, and none of them has an `imported` array, so nothing is counted wrongly. Main already keeps
   this as a list of shapes; that is not new here.

Conclusion: every fix is made where its cause is, and the flags and lists each come with a reason why the cause
can't be removed. Verdict unchanged: CLEAN.
New follow-ups:
- mask.importEffects reports a failed save as an error after its effects are in the session
  (crates/engine/src/cmd/mask_effect_files.rs:499-502). Scenario: read-only prefs.json, import effects: the effects are
  usable and the save is retried, but the agent gets an error and no rows. It would answer with notSaved like its two
  sibling commands.
- A preset or photo that names an imported profile only by id (no profile.look) keeps an id that prefs.json never got
  (crates/engine/src/profile_refs.rs:171, crates/engine/src/cmd/lut_profiles.rs:690). Scenario above; a later import
  with the same group and name takes the id.
Checks for this section: code reading of the diff 47d9fef1..80b50d71 and the paths named. No build or test run (there
is no build cache here and a first build takes about 35 minutes; the probes in 6 are traced through the code, not run).
The test runs listed above are the earlier review's.
