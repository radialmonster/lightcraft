# 6977-d10 report

Branch claude/6977-d10 = claude/6977-d9 (c0e644950) + 3 commits:
- 27ad712de merge of upstream/main f5ebd81e2 (its own commit). No conflicts: crates/engine/src/library.rs and
  docs/whats-new.md merged cleanly (checked: both What's New entries kept, the PR's library.rs code beside main's).
  No catalog format, look version or render cache number is involved in this PR.
- 8c8971923 the removal side derived from state.
- 8d8cb6f30 one more step in a test of that commit (a copy put back by hand under a saved path of another form),
  added after the half-right variants showed two variants the test let through. It is a second commit because the
  first was already pushed and force-pushes are not allowed; squash both when merging if one commit is wanted.
Head: 8d8cb6f308af5ebce51e8df47705c4297af059da. Base: upstream/main f5ebd81e21b2b4211c521389aca3c63daa6ecdfc.

## Root cause
Symptoms (report-6977-d9-review):
- Finding 1: a copy the saved prefs need is removed. Moved or Windows-made library, copy missing, saves failing;
  import v2, v1 again (which restores the very name the saved prefs resolve to), v3: v1's copy is deleted.
- Finding 2: copies nobody needs stay for good: unlocked library, a crash or "quit anyway" between writing a copy and
  a save, an Unsure copy whose list was dropped at close.
Why chain:
- Why was v1's copy deleted? remove_copies_after_prefs_save (d9 library.rs:2155-2177) counted it "never saved":
  its path was not in replaced_copies.
- Why not? write_copy (d9 look_profiles.rs:329) recorded a replaced copy only when the saved path was exactly
  dir.join(name); the opener resolves a saved path by its file name after the last / or \
  (dcp_profiles.rs library_copy). Two rules for "which file do the saved prefs name".
- Why could the orphans of finding 2 stay? The only things that removed a copy were entries in replaced_copies /
  unsaved_copies, filled at import time and emptied at a save or at close. A copy that missed its entry (no lock, a
  crash, a close, an Unsure retry list dropped) was never looked at again.
- Why lists at all? Before content names, a file in Profiles could not be proved ours or re-creatable, so the only
  safe removal was of files this session itself had written or replaced, remembered by hand. That is the one
  decision: removal was decided by a history kept in memory, not by what is on disk and in the saved prefs.
  The next "why" leaves this code: content names (d9) now make a copy provable from its name and bytes.
Other symptoms of the same cause: the d8 and d9 reviews' prefs_unread cases (lists that had to know about prefs they
could not read), the restored-copy special case added in d9 (replaced_copies check in remove_copies_after_prefs_save),
the Unsure retry list, the unlocked-library pile-up, a .cube or .dcp copy orphaned by a crash (never listed at all).
All are gone with the lists: none is left that I can name.
What the rounds had in common: each earlier round added or patched a list to remember one more history case (d8:
held names and saved names; d9: replaced_copies' restored-copy check beside unsaved_copies and prefs_unread). This round removes the history: removal is a function of
the Profiles folder and the profiles at a moment when the session's profiles are the saved ones.

The rule, in one function (crates/engine/src/cmd/lut_profiles.rs remove_unnamed_copies): a file in Profiles goes when
(a) its name is <stem>-<16 lower-case hex>.<xmp|cube|dcp> and its bytes' SHA-256 starts with those 16 digits, and (b)
no profile names it by the opener's rule (dcp_profiles::saved_name, now shared by library_copy and the sweep; compared
in any ASCII letter case), nor as the same file on disk (NamedFiles: a link, another spelling). It runs only from
Session::remove_unnamed_profile_copies (library.rs), which is called after a save of prefs.json lands and at an open
that read prefs.json whole, and returns without doing anything unless the library is on disk, holds its lock, and no
prefs.json.corrupt-* is in the library folder (also when the folder can't be listed). Never while saves fail: only
a landed save calls it.
How it ends finding 1: nothing is removed while saves fail; at the save that lands, or the next open, the saved prefs
are the session's (or were just read), and the copy they name is matched by its file name whatever the path form.
Test a_restored_copy_named_in_another_form_stays_while_saves_fail (moved and Windows forms).
How it ends finding 2: every pass looks at the whole folder, so an orphan from a crash, quit-anyway, an unlocked
session or an Unsure check is removed at the next save that lands or open with the lock held. Tests:
copies_imported_while_saves_fail_go_with_the_save_that_lands_or_the_next_open (both import commands, app ending
before a save), an_unlocked_library_keeps_a_replaced_copy (now: the library opened later with its lock removes it),
the two no-file-id tests (an Unsure copy goes once it can be told apart).
Simpler design considered: no identity check (names only). It fails the shared-through-a-link test: a profile that
reads a copy through a link elsewhere would lose it. NamedFiles already existed for the explicit deletes; it is read
only when a removable candidate exists.

## What went (lines and state)
Removed state: Library.replaced_copies, Library.unsaved_copies, Library.prefs_unread; Added.replaced, Added.written;
write_copy's second result (the replaced path); Session::remove_copies_after_prefs_save; the list-taking
remove_unnamed_copies with its Unsure return. Added: content_name (name parser), the sweep, saved_name (extracted from
library_copy), and a test-only read counter.
Non-test lines of the production files the PR touches (without #[cfg(test)] modules and items), PR against main:
d9 merged onto current main +485 -89 (net +396); d10 +455 -86 (net +369): 27 fewer net lines, five fewer fields.

## Old names (item 2)
A copy named by an earlier version (<stem>.xmp / .cube / .dcp) can't be proved re-creatable, so the rule never
removes it. Left behind: only an XMP Look's legacy copy, once a changed version of that Look is imported (cube and dcp
profiles never replace their copy; their explicit deletes still remove legacy copies as on main). At most one per Look
profile that existed before the upgrade, and it can't grow: every new copy has a content name. Chosen answer: leave
them. An explicit delete of the profile doesn't reach it (the profile names the new copy by then).

## Cost (item 3)
Names first: one listing of Profiles and one of the library folder; a set of the profiles' file names. A candidate is
a content name no profile names; only then NamedFiles reads the named files' identities (once per pass) and the
candidate is read whole and hashed (capped per kind: 64 MiB XMP, 1 GiB cube, the dcp cap). Measured in the test with
2,000 .cube profiles (debug-optimized test build, this container): every copy named: save with cleanup 5.4 ms, the
cleanup alone 2.4 ms, 0 files read, 0 identity reads; one orphan: save with cleanup 10.0 ms (2,000 identity reads),
one file read. It runs on the thread that saves (the window's for UI commands): small enough to stay there.

## Explicit deletes (item 4)
deleteImported / deleteGroup (remove_luts) and deleteCamera keep what they do on main (remove_luts keeps the PR's
named-elsewhere check and reports an Unsure copy in failed). The sweep runs inside their save and removes a
content-named copy first; their own removal then finds it gone. None can simply use the rule alone: a copy with an
earlier version's name, and any copy in a library without its lock, would then stay; deleteCamera's contract (a copy
that can't be removed keeps the profile) needs its own removal before the save.

## Nits (item 5)
- crates/ui-egui/src/tests/preset_import.rs: the two fixed h.step() calls are now step_until(SETTLE, saved and the
  save's error gone from the toast); the toast must still list the failed file afterwards.
- copy_name / COPY_HASH_HEX doc: no longer says names only meet within one profile's copies; it says when two names
  can meet (a 64-bit hash agreement, or an earlier version's name for an id ending in - and 16 hex digits) and that
  either way nothing is mixed or removed without the bytes matching.
- The error for a file with other bytes under a copy's name now ends with a hint: an earlier LightCraft may have
  written another version over it; move that file out of the Profiles folder, then import this one again.

## Neighbour list
- Save points: save_prefs (all callers: imports, renames, deletes, the persist retry, close), save_prefs_or_undo
  (undo only on failure: no sweep then): changed, sweep on a landed save only.
- Open: register_all (lut, dcp) re-root by saved_name, now shared with the sweep: changed (extracted, same result).
- prefs.json states: read whole (sweep at open), missing (no sweep at open), damaged and set aside (no sweep while
  the aside file exists), unreadable/blocked (no save lands, no sweep), partly set aside (aside file: no sweep).
- Lock: held (sweeps), opened unlocked or another process holding it (never sweeps), in-memory/web library (no
  Profiles dir: nothing).
- Writers of copies: write_profile_copy from look_profiles::write_copy, .cube import, dcp import_files: each writes and
  registers the profile in the same command before its one save, so no landed save sits between a write and its
  profile (checked: no save_prefs in look_profiles::add, dcp import_files, profile_refs::refresh).
- Readers: library open, render registration, profile_refs, sidecars (store ids): not affected.
- trusted(): entries whose id can't name a file are dropped at open (main), so a copy only they name is removed at
  that open instead of at the next save; main already drops them from the next save.
- Presets, copy/paste, sync, CLI, control channel, MCP: through the same commands; not affected. Undo: imports are
  not undo steps. Caches: keyed by content; not affected.
- Failure part way: a file that can't be read, listed or removed stays; the next pass tries again; no error is shown
  (nothing the person asked for failed).

## Tests (RUST_TEST_THREADS=2)
New: a_restored_copy_named_in_another_form_stays_while_saves_fail (finding 1, moved and Windows forms, reopen whole and
orphans gone at open); only_an_unnamed_copy_whose_bytes_have_its_names_hash_is_removed (orphans of each kind go; a
foreign file, a copy changed by hand, a legacy name, an upper-case name, another extension, and a copy a profile names
in other letters stay); no_copy_goes_while_the_saved_preferences_are_unknown (missing prefs at open; damaged prefs set
aside: saves keep everything until the aside file is gone); a_cleanup_reads_only_the_files_it_removes (2,000 profiles).
Rewritten: copies_imported_while_saves_fail_go_with_the_save_that_lands_or_the_next_open (replaces ..._never_pile_up;
both commands; save lands / app ends). Extended: an_unlocked_library_keeps_a_replaced_copy (reopen with the lock).
ui-egui a_failed_save_stays_said_past_many_failed_files_and_goes_alone: step_until a settle condition instead of two
fixed steps.
Existing #5769 tests kept unchanged and passing: shared, spelled, linked, unread prefs, two processes, no-file-id,
read-count, dcp tests.
Run without the fix (d9's production files with this round's tests, one build): 6 fail:
a_restored_copy_named_in_another_form_stays_while_saves_fail ("moved: the copy the saved preferences name stays while
saves fail": finding 1 at the reported step), an_unlocked_library_keeps_a_replaced_copy (not removed at the locked
open: finding 2), copies_imported_while_saves_fail_go_with_the_save_that_lands_or_the_next_open,
no_copy_goes_while_the_saved_preferences_are_unknown (its removal half), only_an_unnamed_copy_whose_bytes_have_its_
names_hash_is_removed (orphans never removed), a_cleanup_reads_only_the_files_it_removes (orphan never removed).
dcp: 41 pass either way (unchanged behaviour).
Half-right versions (one build with each variant behind an environment switch, scratch only, not committed; each run
against look_profiles and dcp):
- saved path compared in full instead of by file name: fails the other-form test (after the by-hand step was added;
  before it, the opener's re-rooting hid this variant and the /-only one, so the test was made stricter).
- file name split only at /: fails the other-form test (Windows form).
- case-sensitive name compare: fails only_an_unnamed_copy... (a profile naming its copy in other letters).
- no hash check (name pattern alone): fails only_an_unnamed_copy... (a copy changed by hand removed).
- no lock check: fails an_unlocked_library_keeps_a_replaced_copy.
- no set-aside check: fails no_copy_goes_while_the_saved_preferences_are_unknown.
- names only, no same-file check (a cleanup that ignores a second profile reading the copy through a link): fails the
  link test and the two no-file-id tests.
- a sweep at every open, read or not: fails a_changed_import_never_overwrites_a_copy_unread_prefs_name,
  no_copy_goes_while..., and dcp a_camera_profile_imported_while_the_prefs_are_unread_never_overwrites_a_saved_copy.
- a sweep also after a failed save: fails 6 (both restored-copy tests, the failed-save batch test, the next-save
  tests, the pile-up rewrite).

## Checks
Run (RUST_TEST_THREADS=2), on the final head:
- cargo test -p lightcraft-engine --lib, filters: look_profiles 114 passed; lut_profiles 6; dcp 41; profile_refs 6;
  preset 169 passed, 1 ignored (pre-existing); library 278 passed, 1 ignored (pre-existing). All pass.
- cargo test -p lightcraft-ui-egui --lib preset_import: 10 passed. cargo test -p lightcraft-mcp --lib not_saved:
  2 passed (built with the first commit; the later commit changes only an engine test).
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: clean. cargo clippy -p lightcraft-ui-egui --lib
  --tests: fails only with the known drop_non_drop errors in other ui-egui test files (20, none in preset_import.rs).
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: ok (18 warnings, all in files this PR doesn't touch: immich.rs, import/claims.rs, import/job.rs,
  import_move.rs, devices.rs, disk_space.rs, face_download.rs, preview pool.rs).
- The run without the fix and the nine half-right variants above.
Not run: the full engine suite, the full ui-egui suite (memory), cargo xtask ci / layers / parity / assets (no asset,
command id or crate graph change), Windows and macOS legs (the Windows path form is tested as a string on Linux).

## Regression pass (whole PR against main; inputs whose result differs)
- .cube/.dcp/XMP copy names: <stem>.<ext> → <stem>-<hash>.<ext>; a file with other bytes at the name is not
  overwritten, that file fails with a row naming it and a hint. Intended.
- XMP Look reimport, changed version: main overwrote in place; now a new copy, the old one removed by the next landed
  save or locked open where no profile names it. Unlocked: kept until a locked open. Intended.
- Same text reimported, copy present: nothing written (main rewrote it). Missing: content name comes back (a legacy
  name gets the content name). Intended.
- A save that lands (any command) or an open with prefs read: may now remove content-named files in Profiles that no
  profile names and whose bytes match. Main never removed anything at a save. Intended by the decision; the files
  are provably copies this app wrote and can be made again from their source.
- prefs.json missing at open, then a save lands: content-named copies of the profiles the library no longer lists are
  removed (main kept them for good). Intended by the rule (a landed save makes the session's empty list the saved
  one); a prefs.json put back later from a backup then finds those copies missing, and reimporting brings each back
  under its same name. If the maintainer wants this case kept like the damaged one, the guard is a check at the
  sweep for a missing-at-open prefs.json, which needs a flag again; I left it out as the decision asks for no state.
- Two processes, one holding the lock: the lock holder's save removes a copy the unlocked one wrote and hasn't saved
  yet (main: never removed). That process was opened with the "not locked" warning; its next save would name a
  missing copy, which a reimport of the same file restores under the same name. Accepted; the lock is the guard.
- profile.import / preset.import with a failing save: Ok with rows + notSaved instead of Err (earlier rounds).
- Library open: presets' profile references resolved again (earlier rounds).
- remove_luts: a copy another profile names is kept; one that can't be told apart is kept and reported (earlier
  rounds).
Outside reader's pass: UI-thread work: two directory listings per landed save (2.4 ms at 2,000 profiles), a file read
only for a file about to go. No success after partial work (the sweep reports nothing). No value saved by one path
and used unchecked by another: the sweep and the opener now use one saved_name. No delayed cleanup acting on
something since reused: there is no delayed list any more; each pass decides from the state at that moment. No two
jobs on one folder (the sweep runs inside the command that saves). No fixed frame count left in the PR's tests.

## Reply lines
PRRT_kwDOU1ac_M7JQZDm: Copies stay named after their content (previous round), and removal no longer depends on lists kept in memory: a copy goes only when its name and bytes prove it was ours, no profile names it by the same file-name rule the library uses to open it, the library holds its lock, and the save of the preferences has landed (or they were read whole at open). Tests cover the missing copy reimported while saves fail, in the moved and Windows path forms, then reopened.
REVIEW: The hand-kept lists (replaced, unsaved, unread-prefs) are gone; one rule decides removal from the Profiles folder and the saved preferences, so a copy the saved preferences name can't be removed by a path-spelling mismatch, and orphans from a crash, an unlocked session or an uncertain check are cleaned at the next save or open.

## PR body draft (final state)
Fixes #5769

Import Profiles and Import Presets now finish the whole batch when the library's preferences can't be written (a
read-only or full disk). Every profile, preset and effect is added, and the result reports the save's error beside
what became of each file (`notSaved`; agents and batch runs count the step as failed). Before, the import stopped
after its XMP profiles and left the rest of the batch out.

A profile imported again with new settings no longer overwrites its library copy before the list naming those
settings is saved. Each copy in the library's Profiles folder (XMP profiles, `.cube` LUTs and `.dcp` camera
profiles) is now named after its content: `<name>-<hash>.<ext>`, the hash being the first 16 hex digits of the
SHA-256 of the bytes written. A name never comes to hold another version, so preferences that name a copy find it
either missing or exactly as they saved it: when its copy was missing, when the preferences couldn't be read as the
library opened, or when another session of the same library saved them. A library opened again never reads one
version's colour table or camera profile with another version's settings.

- The same version imported again writes nothing new; if its copy is missing, it comes back under the very name the
  preferences give it, also while saves fail.
- A changed version gets a copy of its own; the old one stays as long as the saved preferences may name it.
- An import never writes over a file in the Profiles folder. A file with other content under a copy's name (edited
  by hand, or written over by an earlier version) is left as it is, and that file's import fails, naming it and
  saying how to go on.
- Libraries made by earlier versions keep their copies and names; nothing is migrated. An earlier version reads the
  new names like any other.

Copies no profile uses any more are removed by one rule, decided from what is on disk and in the preferences, not
from a record of what the session did. A file in the Profiles folder is removed only when:
- its name is one given by content and its bytes still have that hash (so it is a copy this app wrote, and can be
  made again from the file it was imported from), and
- no imported profile names it, by the same rule the library uses to find a saved copy (its file name, whatever form
  the saved path has: another folder, a library moved or made on Windows), nor as the same file under another
  spelling or through a link.
The rule runs after a save of the preferences lands and when the library opens with its preferences read whole; never
while saves fail, never in a library opened without its lock (another process may name the copy), and not while a
damaged `prefs.json` set aside as `prefs.json.corrupt-<time>` is in the library folder. A copy left over from a crash,
from a session that couldn't lock the library or from failed saves is removed at the next save that lands or the next
open. A foreign file, a copy changed by hand and copies with an earlier version's names are never removed. The check
reads the folder's names; a file is read only when it is about to be removed (about 2 ms for 2,000 profiles).
Deleting an imported profile removes its copy as before, and keeps a copy another profile still uses.

A preset names its profile by UUID, name and group; when a library opens, that reference is resolved again against
the profiles its preferences hold, so a preset saved while the preferences couldn't be never applies a profile the
library doesn't have, and picks it up once the profile is imported.

Tests cover failed saves in each import path, reopening after them, a missing copy reimported with failing and with
unreadable preferences, saved paths in a moved and a Windows form, a second process, a library without its lock,
damaged preferences set aside, shared, linked and differently spelled copies, foreign and hand-changed files,
volumes with and without hard links or file ids, a file appearing under a copy's name during publication, the
ordinary reimports, and the cost of the check with 2,000 profiles.

## Follow-ups
- profile.deleteCamera removes the copy before its save (crates/engine/src/cmd/dcp_profiles.rs delete, main's
  behaviour): if the save fails and the app closes, the reopened library lists a camera profile with no file.
  Reimporting the same .dcp restores it under the same name.
