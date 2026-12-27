Reviewed: f6ca05b55271d725b399f37bf65b4984ba043185
Verdict: CLEAN

Review of pull request #6977 at claude/6977-d11, against its merge base with upstream main (5c895eda8).

## Neighbour list (made before reading the author's report)
- Writers of copies into Profiles: look_profiles::write_copy (profile.import, preset.import), the .cube import
  (lut_profiles::import), the .dcp import (dcp_profiles::import_files). All three go through write_profile_copy.
- Removers of files in Profiles: remove_luts (deleteImported, deleteGroup) and deleteCamera (dcp_profiles.rs:193).
  Any other remove, rename or replace in the folder.
- Every save of prefs.json (save_prefs, the persist retry, close, library switch) and the library open, with
  prefs.json readable, missing, damaged, unreadable or blocked (library.rs:2096).
- State outside this session: an older prefs.json put back, a late sync, a second computer or process, two libraries
  sharing Profiles, an older release writing in place over a content-named copy.
- Presets: profile_refs::refresh after imports and deletes, and now at open; presets.json saved while prefs.json fails.
- Photos naming lut:/dcp: ids (develop settings in the catalog).
- Result readers of notSaved: MCP command_batch and lightcraft-cli run (mcp result_failed), the desktop toast
  (run.rs ImportNews, toast_once_saved), the nested `profiles` answer of file.importProfiles / file.importPresets.
- mask.importEffects (add_found no longer saves; its own command saves).
- In-memory and web libraries (no Profiles folder); wasm32 build of the engine.
Compared with the author's list: same places. Nothing missing that has a real scenario.

## The four questions of the brief
1. Does the app still remove or replace a file in Profiles without a person asking? No. The only remove_file calls
   left in the profile code are the explicit deletes (lut_profiles.rs:862 in remove_luts, dcp_profiles.rs:193 in
   deleteCamera), and the diff against main does not touch either. write_profile_copy (lut_profiles.rs:434) never
   replaces: a missing name is published by write_new_group_durable (refuses AlreadyExists), a present name is only
   read and compared. write_copy (look_profiles.rs:320) returns the existing copy for the same text and otherwise
   writes a new content name; main's in-place write_atomic is gone. Save, open, close and the persist retry do no
   file work in Profiles (grep of the whole diff for remove_file / remove_dir / rename / write_atomic / retain:
   only test code). profile_refs::refresh at open (library.rs:1392) changes presets in memory only.
2. Explicit deletes equal main's: yes, same code. Can content names make two profiles share a copy? No: the name is
   <copy_stem(id)>-<16 hex>.<ext>; copy_stem is injective over well-formed ids (lower-case, digits, '-'; device names
   get '_', which no id holds; long ids end in a hash of the id, as on main); a fixed-width suffix makes
   (stem, hash) -> name injective; .cube/.xmp/.dcp have their own extensions. Two profiles only share a file through
   a hand-edited prefs.json, which main has the same way (follow-up below, not this PR's).
3. Thread PRRT_kwDOU1ac_M7JQZDm at its root: yes. The cause was that a copy's name did not say which bytes it holds,
   so a name a saved prefs.json still pointed to could be given to other bytes. Now the name is a function of the
   bytes, so any prefs (readable or not, this session's, another process's, an older backup's) find the name
   missing or holding exactly their bytes. This covers the old-style missing copy too (the new version's name always
   carries a hash, so it never equals <stem>.xmp of an earlier version, except a 64-bit clash or an id ending in
   -<16 hex>, both refused, never replaced). No flag, retry or caller-side check: it is removed at the writer, for
   all three kinds of copy.
4. Every remaining difference from main is needed (see regression pass). What could still go: only the added
   filter in profile_refs::refresh (profile_refs.rs:171), an optimisation that gives main's result (apply returns
   None without profile.look); harmless, a nit at most.

## Root cause
- #5769 / the thread: a copy's file name did not identify its content, so a changed re-import wrote over (or into the
  name of) a copy that saved settings still named, and a failed save left new bytes beside old settings. Fix at that
  place: the name is derived from the bytes and a file under a name is never replaced. Probed another way: a changed
  Look over a missing old-style copy, a missing content-named copy, unreadable prefs, a second process, a file
  appearing during publication; each reaches either a missing file or the saved bytes. Not a symptom fix.
- The batch stopping at a failed save: the save sat inside look_profiles::add and add_found; it now happens once per
  command after the whole batch (lut_profiles.rs:753, preset_files.rs:116, mask_effect_files.rs:499). Root.
- Presets naming a never-saved profile after reopen: a preset's stored id is a cache derived from its reference
  (UUID, name, group); it is now derived again whenever the profile list is loaded, as it already was after imports
  and deletes. That is the cache's own refresh rule, not a special case. Root.
- The automatic removal is gone whole, so the class of findings of rounds d8 to d10 (a needed copy deleted) cannot
  happen; no part of it is left (grep for remove_unnamed, content_name, NamedFiles, prefs_read, copies_read,
  file_identity_strict, saved_name, prefs.json.corrupt: no hits in the PR's code).

## Regression pass (whole diff against main; inputs whose result differs)
- New copy of any kind (.cube, .xmp, .dcp): main <stem>.<ext>, now <stem>-<hash>.<ext>. Intended (#5769, thread).
- File already under the copy's name: main replaced it (write_atomic); now same bytes = reused, other bytes = that
  file's row fails naming it. Intended.
- Look re-import, same text: main rewrote in place; now nothing written, path kept (also an old-style name). Same
  result. Changed text: main overwrote the copy; now a new copy, the old one stays. Intended, documented.
- Look re-import with the copy missing: main wrote <stem>.xmp (or the old path); now the content name. Intended.
- dcp import: only the copy's name changes; the "same profile again" test (same_bytes of p.file) is main's.
- profile.import / preset.import with a failed save: main Err (preset.import stopped before presets and effects);
  now Ok with all rows and notSaved. Intended (#5769; settled in earlier rounds). Successful save: result identical
  to main (no notSaved key). Dry run: no save, as main (add returns changed=false on dry; preset_files saves only
  when something changed).
- mask.importEffects: main saved inside add_found when not dry and not empty; now the command saves when
  changed = the same condition. No difference.
- mcp result_failed: now also counts results with `imported` array + `notSaved`, and the nested `profiles`. Other
  commands with notSaved (map.rs ones, trash, convert) have no `imported`; curves import has no notSaved. So no other
  command's verdict changes. Intended (bot finding 3).
- Desktop toast: unchanged when no notSaved; with notSaved the error is appended once and taken off when a save
  lands (main's toast_once_saved mechanism). Intended.
- Library open: presets' profile ids resolved again. Ordinary library (all refs resolve): no change. prefs.json
  unreadable/blocked or missing: ids of look presets dropped in memory (the reference stays, so the next open with
  readable prefs resolves them back); main kept an id the session didn't have. Intended.
- Saves, close, explicit deletes: main's.
Nothing else differs.

## Outside reader's pass
No new work on the window's thread beyond the import itself (write_copy reads one file of at most MAX_XMP_BYTES for
the same-text check; refresh at open clones only look presets' settings). No success after partial work without
notSaved / failed rows. No delayed cleanup left. Copy names are checked by bytes on every write, so a value saved by
one path is not trusted unchecked by another. Tests use settle/step_until with timeouts, no fixed frame counts.

## Findings
None blocking.

## Nits
1. docs/xmp-interop.md (new paragraph) and whats-new: "brings back a missing copy under the name the preferences
   give it" holds for content-named copies only; for a library of an earlier version (<stem>.xmp) the same text comes
   back under a new content name. Harmless (the next landed save names it); could say "under its content name".
2. docs/xmp-interop.md: "the copies of one profile share its <slug>- start" — profile "pack" and "pack-2" share the
   start "pack-"; a person tidying by hand must keep every file prefs.json names, not just one per prefix. Suggest:
   "keep every file that prefs.json names".
3. lut_profiles.rs write_profile_copy error text advises moving the file in the way out of Profiles; when an older
   release wrote another version over a content-named copy, the current prefs.json may name that file, and moving it
   takes that profile's table away until it is put back. Could add "unless prefs.json names it".
4. The notSaved spec text says the save "is retried"; when prefs.json was unreadable at open (library.rs:2096) no
   retry can land until the library is reopened. The notSaved text itself says so, so nothing is hidden.
5. profile_refs.rs:171 filter is an optimisation, not needed by #5769.

## Follow-ups (main's behaviour, code this PR does not change)
- Explicit delete of a copy that a second profile also names after a hand-edited prefs.json:
  crates/engine/src/cmd/lut_profiles.rs remove_luts (line 846 on this branch, same on main). Scenario: two entries
  naming one file; deleting one removes the other's copy.
- Photos' develop settings naming a lut: id that a failed prefs save never stored: after reopen a later import can
  mint the same id for another profile and the photo renders with it (main has the same state: its import also kept
  the profile in the session after a failed save). crates/engine/src/cmd/lut_profiles.rs mint_id.

## Checks
Run (RUST_TEST_THREADS=2, at f6ca05b55):
- cargo test -p lightcraft-engine --lib, filters look_profiles 98 pass, lut_profiles 6, dcp 41, profile_refs 6,
  preset 172 (1 ignored, pre-existing), library 277 (1 ignored). All pass.
- cargo test -p lightcraft-mcp --lib not_saved: 2 pass. cargo test -p lightcraft-ui-egui --lib preset_import: 10 pass.
- Revert probe: refresh at open removed and the Look copy written in place over the old one (main's write) with the
  rest kept: 6 look_profiles tests fail (a_reimport_never_writes_outside..., a_changed_reimport_keeps_every_copy...,
  a_copys_name_always_holds..., a_failed_prefs_save_keeps_the_batch_going..., a_preset_saved_without_its_profile...,
  ordinary_reimports...). The tests catch a half-right fix in either part. Code restored afterwards.
- cargo clippy --keep-going -p lightcraft-engine -p lightcraft-mcp -p lightcraft-ui-egui --all-targets -D warnings:
  only the 20 known drop_non_drop errors in ui-egui test files this PR doesn't touch; engine and mcp clean.
- cargo fmt --all --check: ok. CRLF in diff: none. Vendor names in added prose or commit messages: none new.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: ok; no warning in a changed file.
- Platform search: write_profile_copy, look_profiles::add, add_found, copy_name have no cfg(windows) / macos / wasm32
  callers; the test's symlink case is cfg(unix).
Not run: full engine and ui-egui suites, cargo xtask ci, Windows and macOS builds, the app itself.
