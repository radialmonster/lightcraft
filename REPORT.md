# 6977-d9 report

Branch claude/6977-d9 = claude/6977-d8 (65707df500d114c49a9612d9cc749642fea2d3e8) + 3 commits:
- 061ce87c4 merge of upstream/main b51c8c56f (its own commit). Conflicts: crates/engine/src/library.rs (the PR's
  copy-name and copy-removal methods beside main's new Immich session methods: both kept, braces rejoined) and
  docs/whats-new.md (both entries kept). No catalog format, look version or render cache number involved.
- d91f20392 the redesign: copies named after their content.
- c0e644950 removes a flag the redesign made redundant (see "What this removes").
Head: c0e644950fec204423bd74d5cc59a875ddc2a919. Base: upstream/main b51c8c56f (merge base), PR head before this round 65707df50.

## Root cause
Symptom (review finding 1 of report-6977-d8-review, and the 06:27 thread): a saved Look profile's copy is missing; the
library opens while prefs.json can't be read (or is open in a second process); a changed version is imported; once
the saved prefs are read again, the profile has v1's settings and reads v2's colour table.
- Why does the reopened library read v2's table? Its saved entry names Profiles/<stem>.xmp and that path now holds v2
  (reproduced on d8 by the reviewer's probe; here by tests::look_profiles::a_copys_name_always_holds_the_bytes_its_
  preferences_were_saved_with, unreadable case, which fails with the name taken from the stem only: see Tests).
- Why did v2 go there? write_profile_copy (d8 cmd/lut_profiles.rs:419-448) took the first name with no file that the
  HeldNames set didn't hold, and with unreadable prefs the set was empty (d8 library.rs:2083-2093 held_copy_names,
  saved_copies empty at library.rs:1302 when prefs aren't read).
- Why can the set be incomplete? It is a list kept in step by hand with whatever prefs exist: it can't know prefs it
  couldn't read, prefs another process saved, or a .corrupt copy the user puts back.
- Why does a name need protecting at all? Because the name says nothing about the content: <stem>.xmp, <stem>_2.xmp,
  … can be given to any bytes, so any prefs naming a path can later find other bytes there. That is the one decision
  in the code: a copy's name was chosen by availability, not by content. The next "why" leaves this code.
Other symptoms of that same cause: the thread's case (readable prefs, failed save, missing copy); a camera profile
deleted while saves fail and reimported in another version (dcp test); a .cube whose saved name is free on disk; a
user restoring a missing copy from a backup and finding another version under its name; the numbered names running
out (MAX_COPY_NAMES) during a long run of failed saves. All are closed by naming each copy after its bytes; none is
left that I can name.
What the rounds had in common: d5 (never write over an existing file), d7 (publish without replacing, for a racing
writer) and d8 (a held-names list for missing files) each protected a name at one more path where it could be reused
for other bytes. This round removes the reuse itself: a name is a function of the bytes, so there is no wrong state
to guard against and nothing to keep in step.

The fix: <stem>-<first 16 hex digits of SHA-256 of the exact bytes written>.<ext> for XMP Looks, .cube and .dcp
(cmd/lut_profiles.rs copy_name; sha256_hex from lightcraft_denoise_core::hash, already used by copy_stem). A file at
that name with the same bytes is the copy (nothing written). A file there with other bytes (edited by hand, damaged,
written in place by an older LightCraft, or a 64-bit clash) is never replaced: that file's import fails with a row
naming the file in the way ("…: another file already has the name of this profile's copy; it is left as it is"); the
rest of the batch goes on. Hash length: names only meet within one profile id's copies (the stem is the id's), so a
clash needs two versions of one profile agreeing in 64 bits (about n²/2^65 for n versions), and even then it is
refused, never mixed. Name length: at most 128 (MAX_COPY_STEM) + 17 + 5 = 150 bytes, lower-case ASCII, digits, `-`,
`_`: valid on every file system and case rule. The stem part keeps the Windows device-name rule.

## What this removes, and what stays
Removed (non-test): Library.saved_copies and copy_files, Session::held_copy_names, HeldNames, copy_names and
MAX_COPY_NAMES (the numbered names), and the d8 tests built on them (a_copy_never_takes_a_name_prefs_hold,
a_missing_copys_name_stays_the_saved_preferences, the numbered-name loops in two copy-failure tests).
Looked at again:
- replaced_copies: still needed. A content name doesn't say when a copy may go: the saved prefs name the replaced
  copy until a save lands. Kept as it was.
- unsaved_copies: still needed so that failed saves don't leave a copy of every version (its d8 second reason, names
  running out, is gone). Its rule needed one change, which content names make visible: a missing copy restored by
  importing its version again comes back under the very name the saved prefs give it; if a newer version then
  replaced it while saves fail, d8's rule counted it as never saved and deleted it at once. Now a written copy whose
  name is waiting in replaced_copies is not counted as unsaved (library.rs remove_copies_after_prefs_save). Test:
  a_restored_copy_the_saved_preferences_name_stays_while_saves_fail.
- prefs_unread: kept. Unreadable prefs may name a missing content name that this session recreates; without it that
  file would be deleted as unsaved when replaced.
- The Unsure retry and NamedFiles: kept. They guard deleting a copy another entry names under another spelling or
  a link (hand-edited prefs); content names don't settle that.
- A first version of this commit added a `created` flag to the writer's result; I removed it in c0e644950: with the
  lock held and prefs read, a same-bytes file already at a name is either the profile's current copy, a replaced one
  waiting (now excluded), or one no prefs name, so the flag changed no outcome.
Line count of the non-test code (production .rs files the PR touches, without their #[cfg(test)] modules), PR
against its base: d8 +603 −85 (net +518) against 47d9fef1; d9 +546 −86 (net +460) against upstream/main. Net −58.

## Old libraries, other versions, other systems
- Copies named by earlier versions (<stem>.xmp, <stem>_2.xmp) stay as they are; no migration. Reimporting the same
  text keeps that file (write_copy's same-text check runs first). A changed version gets a content name and the old
  copy goes after the save, as before. No content name equals an old name (the last 17 characters are `-` and 16 hex).
- If an old library's copy is missing and the same text is reimported, it gets a content name (not the old name);
  the saved entry is whole again once the save lands. Only content names come back by themselves.
- An older LightCraft reads content-named copies like any other path. When it imports a changed version it
  overwrites the profile's copy in place (main's write_copy), as it always did, so that file's name no longer matches
  its bytes. This version keeps reading it; reimporting the version the name stands for is then refused, naming the
  file, until another version is imported (which moves the profile to a new name). Documented here, not in the app.
- Windows, macOS and Linux: paths are re-rooted by file name at open (dcp_profiles::library_copy), names are
  lower-case ASCII, so a library moved between systems or onto a case-insensitive volume reads the same files.

## Neighbour list
- write_profile_copy callers: look_profiles::write_copy (profile.import and preset.import, folders and zips; dry
  runs write nothing), lut_profiles import (.cube), dcp_profiles::import_files (.dcp): changed.
- Copies another session of the library publishes at the same moment: same bytes give the same name (AlreadyExists →
  compared → it is the copy); other bytes are refused. Unit test with hooks, on volumes with and without hard links
  and file ids.
- Readers of copy paths: library open (library_copy, trusted), render registration, deleteImported / deleteGroup /
  deleteCamera / renameImported, profile_refs, sidecars (store the profile id, not the path): not affected; they use
  the stored path.
- Caches: imported profiles are keyed by content already (reimporting_a_look_profile_keys_cached_renders_by_its_content
  passes): not affected.
- prefs.json missing, damaged, unreadable; a save that lands, fails, or is refused while blocked; close, switch,
  reopen; an unlocked library in two processes; an in-memory or web library (no Profiles folder: no copy is written):
  covered by tests or unchanged paths.
- Copy/paste, sync, presets, CLI, control channel, MCP: through the same commands; not affected. Undo: profile and
  preset import are not undoable steps.

## Tests (RUST_TEST_THREADS=2)
New or rewritten:
- tests::look_profiles::a_copys_name_always_holds_the_bytes_its_preferences_were_saved_with: missing copy; prefs
  readable with failing saves, and prefs unreadable at open (the review's probe); changed version imported; reopen:
  old settings, table reported missing, not v2's; the same text imported again while saves fail brings back the very
  saved name; reopen: whole.
- tests::look_profiles::a_copy_never_takes_the_name_another_process_saved: two sessions on an unlocked library; the
  other's saved prefs name a missing copy; a changed version imported here never takes that name.
- tests::look_profiles::a_restored_copy_the_saved_preferences_name_stays_while_saves_fail.
- tests::look_profiles::ordinary_reimports_with_copies_named_after_their_content: same text present (nothing new
  written), from a file of another name (same name), changed version (new name, old goes with the save), two .cube
  files of the same bytes under two names (a copy each; deleting one leaves the other its copy and table).
- cmd::lut_profiles::tests::a_copy_is_named_after_its_bytes and a_copy_never_replaces_a_file_under_its_name (each
  kind of copy; a file with other bytes before the look or racing in is kept and the copy fails naming it; same bytes
  racing in is the copy; no temp file left).
- Existing d8 tests kept and passing: the dcp deleted-while-unsaved test, failed saves, pile-up, unlocked, shared and
  spelled copies, links, uncertain copies, unread prefs.
Half-right versions (each run against the whole filtered suite):
- A: the name from the stem only (no hash): 20 tests fail, among them the unreadable-prefs and second-process tests,
  the ordinary-cases table, the dcp deleted-while-unsaved test and the unit naming test. This is also d8's behaviour in
  the unreadable and second-process cases (its held set was empty there), so those two tests fail without the fix.
- B: a hash of something other than the bytes written (the stem): the same 20 fail. A hash of the source file's name
  is caught by the "v1 again.xmp" step and by the ordinary table's b.xmp step (not run as a variant: the writer never
  sees the source name).
- C: a restored saved name counted as never saved (the replaced_copies check removed):
  a_restored_copy_the_saved_preferences_name_stays_while_saves_fail fails, nothing else.
- D: a cleanup that ignores a second profile (every replaced copy treated as unnamed): 7 fail (shared, spelled,
  linked copies, no-file-id cases, the read-count test).

## Checks
Run (RUST_TEST_THREADS=2):
- cargo fmt --all --check: ok.
- cargo test -p lightcraft-engine --lib, filters look_profiles lut_profiles dcp profile_refs presets preset library
  open_library sidecar persist: 838 passed, 0 failed, 2 ignored (pre-existing). The first four alone: 163 passed.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: ok.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: ok (its warnings are all in main's own files:
  immich.rs, import/claims.rs, devices.rs, face_download.rs, disk_space.rs, preview pool.rs).
- The four half-right variants above, each a full rebuild and run of the first four filters.
Not run: the full engine suite, mcp and ui-egui tests (those crates are unchanged in this round; their PR tests ran
in earlier rounds), cargo xtask ci / layers / parity / assets (no asset, command or crate graph change), Windows and
macOS.

Regression pass (whole PR diff against main, inputs whose result differs):
- .cube and .dcp import: main wrote <stem>.<ext>, replacing any file there; now <stem>-<hash>.<ext>, never replacing.
  A file with other bytes at that name fails that file's row (main overwrote it). Intended.
- XMP Look reimport, changed version: main overwrote the copy in place; now a new content-named copy, the old one
  removed after a save that lands (lock held, prefs read), unless a profile names it. Intended.
- Same text reimported, copy present: main rewrote the same bytes; now nothing is written. Intended.
- Same text reimported, copy missing: main wrote it back at the saved name. Now the same for content names; for a
  copy an earlier version named (<stem>.xmp) it goes to the content name, and the saved entry is whole once a save
  lands (while saves keep failing, a reopen still finds the old name missing). Accepted: an old name can't be told to
  hold these bytes, and no migration is asked for.
- profile.import / preset.import with a failing save: Ok with rows plus notSaved instead of Err (as in d8).
- Library open: a preset's profile reference resolved again (as in d8).
- remove_copies_after_prefs_save: a written copy whose name waits in replaced_copies is no longer unsaved (new; test C).

Outside reader's pass: no new work on the UI thread beyond hashing the bytes already read (one SHA-256 per copy) and
one bounded read when a file already has the name; no success after partial work (a refused name is a failed row);
the delayed cleanup of replaced copies checks the profiles' names at the save that runs it, so a name reused by a
reimport of the same bytes meanwhile is kept (the restored-copy test); no test waits a fixed time.

## Reply lines
PRRT_kwDOU1ac_M7JQZDm: Fixed at the cause: each copy (XMP, .cube, .dcp) is now named after a hash of its bytes, so a name the saved preferences give can only ever hold the bytes they were saved with, whether its file is missing, the preferences were unreadable, or another process saved them. Tests cover a missing copy reimported with failing saves and with unreadable preferences, then reopened, and a second process.
REVIEW: The held-names list of the previous round is gone: content-named copies make the case it could not cover (preferences unreadable at open, or saved by another process) impossible rather than guarded, and the numbered names went with it.

## PR body draft (final state)
Fixes #5769

Import Profiles and Import Presets now finish the whole batch when the library's preferences can't be written (a
read-only or full disk). Every profile, preset and effect is added, and the result reports the save's error beside
what became of each file (`notSaved`; agents and batch runs count the step as failed). Before, the import stopped
after its XMP profiles and left the rest of the batch out.

A profile imported again with new settings no longer overwrites its library copy before the list naming those
settings is saved. Each copy in the library's Profiles folder (XMP profiles, `.cube` LUTs and `.dcp` camera
profiles) is now named after its content: `<name>-<hash>.<ext>`, the hash being the first 16 hex digits of the
SHA-256 of the bytes written. A name therefore never comes to hold another version, so preferences that name a copy
find it either missing or exactly as they saved it: when its copy was missing, when the preferences couldn't be read
as the library opened, or when another session of the same library saved them. A library opened again never reads
one version's colour table or camera profile with another version's settings.

- The same version imported again writes nothing new; if its copy is missing, it comes back under the very name the
  preferences give it, also while saves fail.
- A changed version gets a copy of its own. The old copy is removed by the next save of the preferences that lands
  while the library holds its lock, unless another profile still uses it (also under another spelling, or as a hard
  link). A copy no save ever named goes as soon as a newer version replaces it, so failed saves don't pile copies up.
  A replaced copy that can't be told apart from a file a profile uses stays and is tried again with the next save.
- An import never writes over a file in the Profiles folder. A file with other content under a copy's name (edited
  by hand, or written by another program) is left as it is, and that file's import fails, naming it.
- Libraries made by earlier versions keep their copies and names; nothing is migrated. An earlier version reads the
  new names like any other.

A preset names its profile by UUID, name and group; when a library opens, that reference is resolved again against
the profiles its preferences hold, so a preset saved while the preferences couldn't be never applies a profile the
library doesn't have, and picks it up once the profile is imported.

Tests cover failed saves in each import path, reopening after them, a missing copy reimported with failing and with
unreadable preferences, a second process, replaced and shared copies, volumes with and without hard links or file
ids, a file appearing under a copy's name during publication, and the ordinary reimports (same text, another file
name, a changed version, two files with the same bytes).

## Follow-ups
- profile.deleteCamera removes the copy before its save (crates/engine/src/cmd/dcp_profiles.rs, delete). Scenario:
  the save fails and the app closes; the reopened library lists a camera profile whose file is gone. Reimporting the
  same .dcp now restores it under the same name.
- .cube and .dcp copies aren't recorded in unsaved_copies (they never replace a copy, so none piles up).
- A profile whose copy an older LightCraft overwrote in place: reimporting the version its name stands for is refused
  until another version is imported (see above).
