# 6977-d11 report

Branch claude/6977-d11 = claude/6977-d10 (8d8cb6f30) + 3 commits. Head f6ca05b55271d725b399f37bf65b4984ba043185.
Base: upstream/main 5c895eda86239b2ffa5a8e7fd047f662e0b93899.
- 9aaf0dfb3 merge of upstream/main, its own commit. One conflict: docs/whats-new.md (both sides' entries kept, the
  PR's first). No other file conflicted; no catalog format, look version or cache number is involved in this PR.
- 49dbfd49b the change: removes the automatic removal of copies, whole.
- f6ca05b55 a second, test-only commit: the new kept-files test runs each case on a library of its own and reports
  every lost file at the end (made after the reverted run showed that its first failing case hid the others), and an
  unused test helper goes. It is separate because 49dbfd49b was already pushed (push as soon as it compiles) and
  force-pushes are not allowed; squash when merging if one commit is wanted.

## Root cause
Symptoms (report-6977-d10-review finding 1, and every earlier round): a save or an open deletes a copy somebody still
needs: prefs.json missing at open then any save; an older prefs.json put back; a copy synced from another computer;
two libraries sharing a Profiles folder; before that (d8, d9, d10 rounds) a copy the saved prefs named under another
path form, an unread prefs.json, an unlocked second process, an alias in another letter case.
Why chain:
- Why was the file deleted? remove_unnamed_copies (d10 lut_profiles.rs:1025) deleted every content-named copy that no
  profile of this session named, called after each landed save (d10 library.rs:2115) and at an open (library.rs:1473).
- Why did it think nobody needs it? "No profile of this session names it" was taken as proof. The session's list
  comes from defaults, a lost, older or late prefs.json, or one library of two sharing the folder.
- Why was there a removal at all? Content names (d9) made a changed re-import write a new file instead of over the old
  one, so old copies were left; the PR added a remover for them. The issue (#5769) never asked for one: it asked that a
  failed save never leave old settings beside new bytes. Content names alone do that.
- The decision in the code: the app removing files from Profiles on its own judgement. Every round's finding was one
  more way that judgement was wrong, and each fix (lists kept in memory, the lock check, the read-whole flag, the
  corrupt-prefs check, file identities, aliases) closed one form and left others. The next "why" leaves this code:
  nothing on disk can prove that no backup, sync partner, other library or older release still needs a file.
What the rounds had in common: each patched the rule for "this copy is unused" with one more special case. This
round removes the rule, so the wrong state (a needed copy deleted by the app) can't happen: the only removals left are
the explicit deletes a person asks for, exactly as on main.
Other symptoms of the same cause, now gone with it: the sweep's work on the UI thread at each save (up to a 1 GiB read
of a candidate); a copy deleted while an unlocked session still needs it; presets naming a profile whose copy a
sweep removed. None left that I can name.
Simpler design considered: none simpler; this is the removal of the mechanism. What it leaves: a changed re-import's
old copy stays in Profiles (as copies of older versions did), said in docs/xmp-interop.md.

## What went (lines and state)
Production files against the merged d10: +13 -377 (net -364). Tests: +165 -765. Whole PR against main: d10 +2003 -99,
now +1033 -93 (18 files; crates/catalog/src/safe_file.rs no longer changed).
Removed: remove_unnamed_copies, content_name (the name parser), Session::remove_unnamed_profile_copies, its two
callers (after a landed save, at an open), the prefs_read flag at open, the lock and prefs.json.corrupt-* checks, the
whole-read of candidates, COPIES_READ / copies_read_on_this_thread, NamedFiles / NamedIdentities / Identity / Use /
read_identity / NO_FILE_ID / without_file_ids (lut_profiles), dcp_profiles::saved_name (library_copy back to main's
form), and in the catalog crate FileIdentity, IdentityKey, FileIdentityRead, file_identity_strict and the identity-read
counter (safe_file.rs back to main). remove_luts and the deleteImported / deleteGroup descriptions are main's again.
Leftover grep (remove_unnamed, content_name, NamedFiles, copies_read_on_this_thread, identity_reads_on_this_thread,
file_identity_strict, saved_name, prefs_read, COPIES_READ, prefs.json.corrupt): no hits in the PR's code; the only
hits are main's own (safe_file NO_FILE_IDS fault flag, tests/settings_files.rs corrupt-prefs test).

## Item 2: explicit deletes
deleteImported, deleteGroup and deleteCamera do what main does. The check that a copy another profile names is kept
went: a copy's name is <its profile's stem>-<hash>.<ext>, stems come from unique well-formed ids (lower-case, digits,
'-' only; long ids end in a hash of the id), and each kind has its own extension, so two profiles never share a copy,
even with the same bytes. Test: ordinary_reimports_with_copies_named_after_their_content (two .cube files with the
same bytes under two names: a copy each; deleting one leaves the other its copy and its table), passing without the
check. Two profiles naming one file only happens with a hand-edited prefs.json (the maintainer's earlier note: "Explicit
removal already had a shared-file problem on the base"): main's own, a follow-up.

## Item 3: the same file imported again and again
Same bytes, same name: no growth. ordinary_reimports_with_copies_named_after_their_content now imports a Look's v1
and v2 back and forth four times from files of other names (the folder holds exactly the two copies throughout) and
the same .cube three more times (existing, nothing written).

## Item 4: clippy
The review's finding 2 (tests/look_profiles.rs:1226) was in a removed test. clippy -D warnings --all-targets
--keep-going on lightcraft-engine, lightcraft-mcp, lightcraft-catalog, lightcraft-ui-egui: clean except the 20 known
drop_non_drop errors in ui-egui test files this PR doesn't touch (icon_button_tests, tests_text_button,
point_color_controls_tests, history_sdk_action_tests, date_picker/interaction_tests).

## Neighbour list
- Writers of copies (write_profile_copy from look_profiles::write_copy, .cube import, dcp import_files): unchanged
  from d10 (content names kept).
- Every save of prefs.json (save_prefs, its ~46 callers, the persist retry, close, library switch): changed, no file
  work after a save any more (main's behaviour).
- Library open: changed, no file work (main's); prefs.json read whole / missing / damaged / unreadable all alike now.
  profile_refs::refresh at open: kept (needed by the batch that goes on past a failed save, see regression pass).
- Explicit deletes (remove_luts, deleteCamera): changed back to main's.
- Lock, unlocked second process, in-memory and web libraries (no Profiles folder): not affected (no removal).
- Shared or synced Profiles folders, backups of prefs.json, older releases: covered by the new test.
- Undo / redo: imports and profile deletes are not undo steps; not affected. Copy/paste, sync, presets, CLI, control
  channel, MCP: through the same commands; result shapes unchanged from d10 except the delete descriptions (main's).
- CPU / GPU / web worker, caches: not affected (no rendering or cache key change).
- Failure part way: nothing runs after a save now; a failed explicit delete reports the file as on main.
- cfg(windows) / macOS / wasm32 uses of the changed functions: searched the whole repository for write_profile_copy,
  look_profiles::add, mask_effect_files::add_found, library_copy, and every removed item; no platform-gated caller.
  The removed FileIdentity had Windows and non-unix arms; nothing else used them.

## Tests
New: saves_and_opens_keep_every_file_in_the_profiles_folder (the review's four probes, each on its own library with
its source files deleted: prefs.json missing then a save and an open, and put back afterwards; an older prefs.json put
back; a content-named copy arriving from another computer; two libraries sharing Profiles through a link, unix only,
each importing and saving). Rewritten: a_changed_reimport_keeps_every_copy_with_failing_and_landing_saves (was
a_replaced_copy_goes_with_the_next_save_after_a_failed_one; both import commands, save failing, another command's
save landing, reopen). Changed: a_failed_prefs_save_keeps_the_batch_going_and_the_saved_copy_with_its_settings (the
replaced copy stays after the landing save), ordinary_reimports_with_copies_named_after_their_content (old copy stays;
items 2 and 3).
Removed (they pinned the removal or its guards): an_uncertain_copy_no_save_named_is_tried_again_by_the_next_save,
a_restored_copy_the_saved_preferences_name_stays_while_saves_fail, copies_imported_while_saves_fail_go_with_the_save_
that_lands_or_the_next_open, an_unlocked_library_keeps_a_replaced_copy, an_unlocked_library_keeps_a_copy_its_saves_
never_named, a_copy_two_profiles_name_stays_while_one_still_names_it, a_copy_another_profile_names_under_another_
spelling_stays, a_copy_is_kept_when_the_prefs_could_not_be_read_at_open, a_copy_two_profiles_share_through_a_link_
stays_while_one_is_deleted, a_saved_copy_survives_a_session_whose_prefs_could_not_be_read, a_cleanup_reads_each_
file_once, a_deleted_profiles_copy_without_a_file_id_goes_unless_a_kept_file_has_its_length, a_replaced_copy_without_
a_file_id_goes_when_its_length_differs, a_restored_copy_named_in_another_form_stays_while_saves_fail, only_an_unnamed_
copy_whose_bytes_have_its_names_hash_is_removed, no_copy_goes_while_the_saved_preferences_are_unknown,
a_cleanup_reads_only_the_files_it_removes; catalog a_file_identity_matches_the_strict_comparison (with its function).
Kept for the thread (content names): a_copys_name_always_holds_the_bytes_its_preferences_were_saved_with (missing
copy, reimport with a failed save, reopen; readable and unreadable prefs), a_copy_never_takes_the_name_another_process_
saved, a_changed_import_never_overwrites_a_copy_unread_prefs_name, a_preset_saved_without_its_profile..., the dcp
tests, and lut_profiles' two unit tests.
Run without the fix (d10's production code put back, this round's tests; one build): 4 fail:
saves_and_opens_keep_every_file... (all four probes lose files: missing prefs 3 files, older prefs the later copy,
the synced copy, both sides of the shared folder), a_changed_reimport_keeps_every_copy..., a_failed_prefs_save_keeps_
the_batch_going..., ordinary_reimports... dcp: 41 pass either way.
Half-right versions (same build, switch by environment, scratch only): removal only at open kept (save sweep off):
the same 4 fail; removal only after saves kept (open sweep off): saves_and_opens... (all four probes still list
losses) and a_changed_reimport... fail. Before the per-case restructure the probe test stopped at its first case;
restructured, every probe fails on its own in all three runs.

## Checks
Run (RUST_TEST_THREADS=2) on the final code:
- cargo test -p lightcraft-engine --lib, filters: look_profiles 98 passed; lut_profiles 6; dcp 41; profile_refs 6;
  preset 172 passed, 1 ignored (pre-existing); library 277 passed, 1 ignored (pre-existing). All pass. (Built with
  -p engine -p mcp -p ui-egui together at 49dbfd49b: the same filters passed, library 278 with the features unified.)
- cargo test -p lightcraft-ui-egui --lib preset_import: 10 passed. cargo test -p lightcraft-mcp --lib not_saved:
  2 passed (built at 49dbfd49b; the later commit changes only an engine test).
- cargo fmt --all --check: ok. git diff --check against main: ok.
- cargo clippy --keep-going -p lightcraft-engine -p lightcraft-mcp -p lightcraft-catalog -p lightcraft-ui-egui
  --all-targets -- -D warnings: only the 20 known drop_non_drop errors in ui-egui test files (item 4).
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: ok (18 warnings, all in files this PR doesn't
  touch: immich.rs, import/claims.rs, import/job.rs, import_move.rs, devices.rs, disk_space.rs, face_download.rs,
  preview pool.rs).
- The run without the fix and the two half-right variants above.
Not run: the full engine and ui-egui suites (memory), cargo xtask ci / layers / parity / assets (no asset, command id
or crate graph change), Windows and macOS builds (no platform-gated caller changed; the removed code's Windows arm is
gone with it).

## Regression pass (whole diff against main; inputs whose result differs)
- Copy names <stem>.<ext> -> <stem>-<hash>.<ext> for .cube, XMP and .dcp. Needed: #5769 and PRRT_kwDOU1ac_M7JQZDm.
- A file under a copy's name with other bytes: main replaced it, now that file's row fails, naming it. Needed (the
  name must never hold other bytes).
- A changed Look re-import: main wrote over the copy; now a new copy, the old one stays for good. Needed (#5769); the
  leftover is the one visible cost, documented.
- The same text re-imported: nothing written (main rewrote it); a missing copy comes back under its content name.
  Follows from content names.
- profile.import / preset.import with a failed prefs save: main returned an error and preset.import stopped before its
  presets; now Ok with every row and notSaved; MCP command_batch, lightcraft-cli run and the desktop toast count it as
  failed. Settled in earlier reviews (keep notSaved); mask.importEffects saves only when effects changed (main also
  returned early on a dry or empty batch: same result).
- Library open: presets' profile references resolved again against the loaded profiles. Needed because a batch
  now saves presets.json while prefs.json fails (no preset may apply a profile the library lacks); the filter added
  to profile_refs::refresh (only presets with a profile.look) gives main's result and spares a settings clone per
  preset at each open.
- Saves and opens: no file work, as on main. Explicit deletes: main's.
Nothing else differs; nothing left went back to main's code this round beyond the removed mechanism.
Outside reader's pass: no work on the window's thread added (the per-save sweep is gone); no success after partial
work beyond notSaved, which is reported; no delayed cleanup left; no value saved by one path and read unchecked by
another (copy names are checked by bytes on every write).

## Reply lines
PRRT_kwDOU1ac_M7JQZDm: A copy is now named after its content (`<name>-<hash>.<ext>`), so a name can only ever hold the bytes it was saved with: the missing copy's name is never given to the changed version, and the library reopened after the failed save reads the old settings with no table rather than the new table. The test imports the changed Look over a missing copy while the save fails, then reopens, with the preferences readable and unreadable; and the app no longer removes copies from the Profiles folder on its own.
REVIEW: The automatic removal of unused copies is gone entirely: the app never deletes a file from the Profiles folder unless a person deletes the profile, so a missing, restored or synced prefs.json, or a Profiles folder shared by two libraries, can't lose a copy (one test per case). The copy a changed re-import leaves behind stays, as copies from older versions do; docs/xmp-interop.md says how to tell and remove it. The clippy error in the test file went with the removed tests.

## What's New (final entry, first section of Unreleased)
### A profile import that can't save its list finishes the batch
- Import Profiles and Import Presets no longer stop partway when the library's preferences can't be written (a
  read-only or full disk): every profile, preset and effect of the batch is added, and the import says the save's
  error beside what became of each file (`notSaved` for agents, which count the step as failed). Before, the import
  stopped after its XMP profiles, and the camera profiles, presets and effects of the same batch were left out.
- A profile imported again with new settings no longer overwrites its copy in the library before the list naming
  those settings is saved: if the save fails and the app is closed, the profile reopens as it was, with its own
  colour table. The earlier version's copy stays in the library's Profiles folder: LightCraft never removes a file
  there on its own (deleting an imported profile still removes its copy).
- A profile's copy in the library's Profiles folder is now named after its content, ... (unchanged from d10)
- A preset imported beside a profile whose save failed ... (unchanged from d10)

## Pull request
Title: Keep each imported profile's copy with the settings saved for it

Body:
Fixes #5769

Import Profiles and Import Presets now finish the whole batch when the library's preferences can't be written (a
read-only or full disk). Every profile, preset and effect is added, and the result reports the save's error beside
what became of each file (`notSaved`; agents, `lightcraft-cli run` and the MCP `command_batch` tool count the step as
failed, and the desktop toast says it). Before, the import stopped after its XMP profiles and left the rest of the
batch out.

A profile imported again with new settings no longer overwrites its library copy before the list naming those
settings is saved. Each copy in the library's Profiles folder (XMP profiles, `.cube` LUTs and `.dcp` camera
profiles) is now named after its content: `<name>-<hash>.<ext>`, the hash being the first 16 hex digits of the
SHA-256 of the bytes written. A name never comes to hold another version, so preferences that name a copy find it
either missing or exactly as they saved it: when its copy was missing, when the preferences couldn't be read as the
library opened, or when another session of the same library saved them. A library opened again never reads one
version's colour table or camera profile with another version's settings.

- The same version imported again writes nothing new; if its copy is missing, it comes back under the very name the
  preferences give it, also while saves fail. Importing the same file again and again never grows the folder.
- A changed version gets a copy of its own. The earlier version's copy stays: LightCraft never removes a file from
  the Profiles folder on its own, only when a person deletes the profile (as before). Whether a file there is still
  needed can't be told from the library alone (a backup of the preferences, a synced computer or another library
  sharing the folder may name it), so it is left to the person; docs/xmp-interop.md says how to tell an older copy.
- An import never writes over a file in the Profiles folder. A file with other content under a copy's name (edited
  by hand, or written over by an earlier version) is left as it is, and that file's import fails, naming it and
  saying how to go on.
- Libraries made by earlier versions keep their copies and names; nothing is migrated. An earlier version reads the
  new names like any other.

A preset names its profile by UUID, name and group; when a library opens, that reference is resolved again against
the profiles its preferences hold, so a preset saved while the preferences couldn't be never applies a profile the
library doesn't have, and picks it up once the profile is imported.

Tests cover failed saves in each import path and reopening after them, a missing copy reimported with failing and
with unreadable preferences, a second process, the ordinary and repeated reimports, two profiles with the same bytes,
a file appearing under a copy's name during publication on volumes with and without hard links or file ids, and
saves and opens that keep every file in the Profiles folder when the preferences are missing, restored from an older
backup or synced late, and when two libraries share the folder.

Checks: engine tests (look_profiles, lut_profiles, dcp, profile_refs, preset, library), ui-egui preset_import, mcp
not_saved, fmt, clippy -D warnings on all targets (ui-egui's lib tests stop on main's own drop_non_drop errors in
other files), the wasm check. Not run: the full suites, Windows and macOS builds.

## Follow-ups
- Main's explicit delete (remove_luts, crates/engine/src/cmd/lut_profiles.rs remove_luts; deleteCamera in
  dcp_profiles.rs) removes a copy that a second profile also names when prefs.json was edited by hand to make two
  entries name one file (another spelling or letter case). Main's behaviour, not changed here; an issue of its own if
  wanted.
