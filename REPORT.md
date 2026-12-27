# 6977-d8 report

Branch claude/6977-d8, head 65707df500d114c49a9612d9cc749642fea2d3e8, base 80b50d715ded7ee826f0cf7bd024ea77d9a89da8 (the PR head), one commit on top.
No merge of main (PR merge base 47d9fef1).

## Root cause (thread PRRT_kwDOU1ac_M7JQZDm, valid)
Symptom: a saved Look profile whose library copy is missing, imported again with another colour table while the
preferences can't be saved, reopens with the old settings and the new table.
- Why does the reopened library read the new table? Its saved entry names Profiles/<stem>.xmp, and that path now
  holds the new copy (reproduced: tests::look_profiles::a_missing_copys_name_stays_the_saved_preferences fails at
  80b50d7, look_profiles.rs:459 "the new copy doesn't take the name ...").
- Why did the new copy go there? write_profile_copy (cmd/lut_profiles.rs:421 at 80b50d7) takes the first name with
  no directory entry; the missing copy's name has none.
- Why is "no directory entry" the test? The session never knew which names its prefs on disk hold. It kept lists of
  files (replaced_copies, unsaved_copies), and every earlier round (d5: never write over an existing file; d7:
  publish without replacing) protected the prefs' copies through the files on disk. That is the decision: who owns a
  name was read from the disk, not from the prefs that name it. A name stays the prefs' whether its file is there
  or not.
Other symptoms of the same cause, all closed by the fix: a camera profile deleted while the prefs can't be saved
(profile.deleteCamera removes the copy and the entry, the save fails) and then imported again in another version
mints the same id, takes the deleted copy's name, and the reopened library loads the new bytes under the old entry
(tests::dcp::a_camera_profile_deleted_while_the_prefs_cant_be_saved_keeps_its_copys_name fails at 80b50d7); a .cube
whose saved name is free on disk the same way (same writer); a user who later restores the missing copy from a backup
would have found another version under its name.
Fix (one rule, one place): Library.saved_copies holds the copy paths the prefs on disk name: read at open from the
prefs as read (refused ids included, they are still in the file), replaced by each save of prefs.json that lands.
Session::held_copy_names = those plus the session's own entries (saved or not). The one writer of XMP, .cube and .dcp
copies, write_profile_copy, skips any held name (by file name, any case, after the last / or \, as the open's
library_copy reads Windows paths); the existence check stays for files no prefs name. No new flag or retry; the state
added is the list of what the prefs on disk name, which the simpler design (session entries only) lacks: a deleted
or refused entry is gone from the session but not from prefs.json (that half-right version fails the .dcp test).
Prefs that could not be read at open: saved_copies is empty. Damaged ones were set aside and are never read as the
prefs again (a save that lands replaces them; until then a reopen finds them damaged again). Unreadable ones
(blocked) are never overwritten, so no save lands and nothing the session writes is ever named; but their names are
unknown, so a name whose file is missing can still be taken there (only existing files are protected). Stated in
the doc of held_copy_names; follow-up below.

## Neighbour list
- write_profile_copy callers: look_profiles::write_copy (profile.import and preset.import Looks, dry runs never
  write), lut_profiles import (.cube), dcp_profiles::import_files: changed, one held set per batch (copies written
  earlier in the batch exist on disk).
- Same-text reimport (write_copy returns the existing copy): not affected.
- Names freed: a landed save replaces saved_copies, so a name only the old prefs held is free again (test), and a
  copy no save named stops being held once its entry moves on: copies_imported_while_saves_fail_never_pile_up still
  passes (no pile-up while saves fail).
- replaced_copies / unsaved_copies / remove_unnamed_copies / Unsure retry: not affected; a replaced copy's name now
  also stays held until the save that frees it, so a delayed removal can never hit a newer copy under that name.
- Library open: folder, web/in-memory (same open path; wasm check ok), library switch (per library), refused ids
  (held), prefs missing (none held), prefs damaged or unreadable (above).
- profile.deleteImported / deleteGroup (save_lists_or_undo puts entries back on failure), renameImported,
  profile.deleteCamera (deletes before saving): covered by the saved list.
- Unlocked library (another process may save other prefs): existing files protected as before; a missing file named
  only by the other process's prefs is not known here (follow-up).
- Presets, sidecars, copy/paste, sync, CLI, control channel, MCP: they go through the same commands; not affected.
- Undo/redo: profile and preset import are not undoable steps.

## Tests (RUST_TEST_THREADS=2)
- tests::look_profiles::a_missing_copys_name_stays_the_saved_preferences: import, close, remove the copy, reopen,
  block prefs.json, reimport a changed Look; reopen: the saved entry keeps its settings and its table is reported
  missing, not the other version's; after landed saves the old name is taken again.
- tests::dcp::a_camera_profile_deleted_while_the_prefs_cant_be_saved_keeps_its_copys_name: reopen, block prefs,
  deleteCamera (fails), reimport another version (same id); reopen: the saved entry's file is not the new bytes.
- cmd::lut_profiles::tests::a_copy_never_takes_a_name_prefs_hold: .xmp/.cube/.dcp, a held missing name, a held name
  in another case under a Windows path; other stems stay free.
Reverted fix (no name held): all three fail. Half-right versions tried, each fails at least one: session names only
(.dcp test), names not read at open (.dcp test), names not replaced by a landed save (Look test, last step),
case-sensitive names and Path::file_name instead of the separator split (unit test).

## Regression pass (inputs whose result differs from 80b50d7)
- write_profile_copy: a name some prefs hold but no file has now goes to the next name (intended). Everything else
  as before: a name with a file is skipped, a name no prefs hold and no file has is taken.
- A name held in another case (Pack.xmp vs pack.xmp) on a case-sensitive volume is skipped too: one name further,
  harmless.
- A name the saved prefs held is free again only after a save lands; while saves fail, a missing saved copy's
  profile gets _2, _3... (one per version, the unsaved one removed as before), not unbounded.
Every difference is the one the thread asks for.

## Checks
Run: cargo fmt --all --check (ok); cargo clippy -p lightcraft-engine --lib --tests -- -D warnings (ok); engine lib
filtered look_profiles|lut_profiles|dcp|profile_refs|presets|preset|open_library|sidecar|persist: 587 passed, 0 failed,
1 ignored (pre-existing); cargo check --target wasm32-unknown-unknown -p lightcraft-engine (ok).
Not run: full engine suite, mcp/ui-egui/catalog tests (crates unchanged), cargo xtask ci, Windows and macOS runs.

## Reply lines
PRRT_kwDOU1ac_M7JQZDm: Fixed at the copy writer: the library now keeps the copy names its saved preferences hold (as read at open, as written by each save that lands), and no new XMP, .cube or .dcp copy takes one of those or the session's own, whether the file is there or not. Tests cover a missing Look copy reimported while the save fails and then reopened, and a camera profile deleted and reimported while the save fails.
REVIEW: The note is fixed at its cause (a name counted as free when no file had it); preferences that couldn't be read when the library opened are the one case where the names are unknown, and there only existing files are protected, as the doc of held_copy_names says.

## PR body draft (final state)
Fixes #5769

Import Profiles and Import Presets now finish the whole batch when the library's preferences can't be written (a
read-only or full disk). Every profile, preset and effect is added, and the result reports the save's error beside
what became of each file (`notSaved`; agents and batch runs count the step as failed). Before, the import stopped
after its XMP profiles and left the rest of the batch out.

A profile imported again with new settings no longer overwrites its library copy before the list naming those
settings is saved. The new version gets a copy of its own; the old copy is removed by the next save of the
preferences that lands while the library holds its lock, unless another profile still uses it (also under another
spelling, or as a hard link). A copy no save ever named goes as soon as a newer version replaces it, so failed saves
don't pile copies up. A replaced copy that can't be told apart from a file a profile uses stays and is tried again
with the next save while the library is open.

Each copy is published without replacing anything, so a copy that another session of the same library writes at the
same moment keeps its contents; the second takes the next free name. A new copy also never takes a name the saved
preferences give a copy that is missing (removed by hand, or a camera profile deleted while the preferences couldn't
be saved), so a library opened again never reads one version's colour table or camera profile with another version's
settings. When the preferences couldn't be read as the library opened, existing files in the Profiles folder are
never written over.

A preset names its profile by UUID, name and group; when a library opens, that reference is resolved again against
the profiles its preferences hold, so a preset saved while the preferences couldn't be never applies a profile the
library doesn't have, and picks it up once the profile is imported.

Tests cover failed saves in each import path, reopening after them, replaced and shared copies, volumes with and
without hard links or file ids, a copy name taken during publication, and a missing copy's name.

## Follow-ups
- Prefs.json unreadable at open (blocked): the names it holds are unknown, so a copy can take the name of a missing
  file it names (library.rs held_copy_names). Scenario: prefs.json unreadable, a saved Look's copy missing,
  reimport, then prefs readable again. Rare double fault.
- Unlocked library open in two processes: names only the other process's prefs hold (file missing) are not known.
- From earlier rounds, still open: profile.deleteCamera deletes the copy before its save (dcp_profiles.rs delete);
  .cube and .dcp copies not recorded in unsaved_copies; same-length replaced copies on volumes without file ids.
