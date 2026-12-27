Reviewed: 72cbbeb4b8e7d5ae787c48d9c9762f798b109f9a
Verdict: CLEAN

PR #6977 (issue #5769) as a whole, against merge base 47d9fef1 with upstream main. Newest commits b5a9a7d1 (free copy
names, one identity read per file) and 72cbbeb4 (length rule for files without an identity) read with care.

Neighbour list (made before reading the author's report)
- Copy writers: XMP Look (look_profiles::write_copy), .cube (lut_profiles::import), .dcp (dcp_profiles::import_files).
- Copy readers: register_all / library_copy rebase at open (moved library; works for _N names), same_copy (.cube
  dedupe), same_bytes (.dcp dedupe), develop.profile.
- Copy removal: remove_luts (profile.deleteImported, profile.deleteGroup, desktop toast), profile.deleteCamera
  (unchanged), remove_unnamed_copies after a save that lands, remove_copies_after_prefs_save (never-saved copies).
- Prefs save paths: profile.import, preset.import, mask.importEffects, Session::persist retry, close / switch / reopen,
  unlocked library, in-memory library, prefs.json damaged or unreadable at open.
- Result readers: mcp result_not_saved (command_batch, lightcraft-cli run, snapshot), desktop file.importProfiles /
  file.importPresets (nested `profiles`), import toast and toast_once_saved, command catalogue descriptions, docs.
- Dispatch: generic not_saved_in_result / persist() after the command (imports produce no log records, unaffected).
- Platforms: unix inode identity, Windows file index (0 = unknown) plus length, other targets canonicalize;
  case-insensitive volumes (slugs are lowercase; symlink_metadata sees any case), volumes without file ids, web (no
  on-disk Profiles, no copies).
The author's list covers all of these; nothing missing with a real scenario.

Regression pass (inputs whose result differs from main)
- profile.import / preset.import with a failing prefs save: Err on main; now Ok with every row plus `notSaved`
  (intended, the issue). mask.importEffects: same answer as main (still Err), saves under the same condition.
- preset.import: one save after the batch instead of up to two; skipped when nothing changed (same condition as main).
- Re-import of a Look with the same text: main rewrote the same bytes; now no write (same result).
- Re-import of a Look with changed text: main overwrote the copy; now a new free name, old copy removed after the next
  save that lands while the lock is held, unless a profile names it (intended).
- Any copy (.xmp/.cube/.dcp) whose name is already taken in Profiles (orphan, unread prefs' copy): main overwrote;
  now <slug>_2.<ext>, ... (intended, thread X2).
- profile.deleteImported / deleteGroup: a copy another remaining profile names (also by alias) was deleted on main;
  now kept. A copy that can't be told apart (no identity, same length) is kept and listed in `failed` (intended).
- command_batch / cli run: any result with an `imported` array and `notSaved`, top level or under `profiles`, now
  counts as failed. Only profile.import and preset.import produce that shape (checked every notSaved writer: map.rs,
  trash, convert have no `imported`). Intended.
- Import toast: the save error is said apart from the file problems and taken off when a save lands (intended).
Every difference is intended by the issue or a review thread.

Thread replies checked
- PRRT_kwDOU1ac_M7JK_X1: true. NamedFiles builds the named identities lazily once per pass and reads each copy once;
  aliases still match by identity; the read-count test asserts a relation (<= 4*(n+1)) on a thread-local counter,
  safe at 2 test threads.
- PRRT_kwDOU1ac_M7JK_X2: true. write_profile_copy never replaces an existing entry, for all three kinds; the
  unread-prefs test imports changed text first.
- 72cbbeb4: the index now reproduces same_file_strict's pair rule (different lengths = different files; unreadable
  metadata on either side = can't tell). Traced every Identity/Use combination against compare_files.

Findings
None blocking.

Nits
1. crates/engine/src/cmd/lut_profiles.rs (NamedFiles::names, remove_luts): a copy whose own metadata can't be read
   (Unknown(None)), or any copy while a named file is unreadable, is reported as "kept: it can't be told apart from a
   file another imported profile uses". The real cause is the unreadable metadata; the row could carry that error.
2. Volumes without file ids, or libraries opened without the lock: a changed Look whose new copy has the same length
   as the previous one leaves that copy behind for good (Unsure / no lock), where main overwrote in place. No data
   loss, only orphans; after 1000 such versions write_profile_copy runs out of names. Two entries of one Profiles
   folder whose lowercase names differ, neither a link, are distinct files, which could settle Unsure there.
3. profile.import saves, then dispatch's persist() may retry the failed prefs save at once; if that retry lands, the
   result still says notSaved. Harmless (the landed save clears the warning and the toast's save part).

Out-of-scope follow-ups (agree with the author's list)
- profile.deleteCamera deletes a .dcp copy without checking other entries (crates/engine/src/cmd/dcp_profiles.rs,
  fn delete): two entries naming one copy lose it.
- .cube and .dcp copies are not recorded in unsaved_copies (lut_profiles.rs import, dcp_profiles.rs import_files).
- write_profile_copy: the free-name check then rename races another writer of the folder.

Checks run
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-catalog -p lightcraft-engine -p lightcraft-mcp --lib --tests -- -D warnings: ok.
- RUST_TEST_THREADS=2: engine lib tests filtered look_profiles|lut_profiles|dcp 145 passed; catalog lib safe_file
  26 passed; mcp lib filtered not_saved|import 6 passed.
- CRLF: none. No other vendor names in new prose (one edited description line keeps pre-existing format names).
Not run: revert-and-run of the newest tests (relied on reading: the old "any unknown keeps" rule fails the
"base gone"/"noid gone" deletions); wasm check (target not installed here); ui-egui tests (preset_import); full
suites; cargo xtask ci; Windows/macOS runs.
