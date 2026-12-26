Reviewed: b5a9a7d1870ca2d3f07fe90360297a9dde1060fe
Verdict: NOT CLEAN

Review of PR #6977 (fix/issue-5769) as a whole at claude/6977-d5, against its merge base 47d9fef1b. Most care went to the
newest commit b5a9a7d18 (unread-prefs overwrite, per-pair identity reads) and 2eeef514f (nested notSaved).

Neighbour list (made before reading the author's report)
- Copy writers into Profiles/: XMP Looks (look_profiles::write_copy), .cube (lut_profiles::import), .dcp
  (dcp_profiles::import_files); the unchanged-text path that keeps the own copy.
- Copy removers: remove_unnamed_copies after a save that lands (import, retry, any later save), remove_luts
  (profile removal), profile.deleteCamera, close / library switch with replaced copies pending.
- State: prefs_unread, unsaved_copies, replaced_copies, lock held or not, in-memory library (no Profiles folder).
- Identity: same_file_strict vs the new file_identity_strict on Unix, Windows (file index 0, ReFS, a file that can't
  be opened, length short-cut), wasm/other (canonicalize); case-insensitive volumes, hard links, `..` spellings.
- Result readers: result_not_saved in MCP command_batch and `lightcraft-cli run`, the desktop file.importProfiles /
  file.importPresets nesting under `profiles`, the import toast; command catalogue descriptions; docs.
- Tests: does each fail reverted, and on a half-right fix (only Looks, only .cube, only the cached named side).
The author's list covers all of these except the Windows short-cut below.

Findings
1. Medium (Windows): the identity index drops same_file_strict's length short-cut, so on a volume without file ids
   nothing is ever cleaned up and a removed profile's copy is kept silently.
   crates/engine/src/cmd/lut_profiles.rs:836 and :850, with crates/catalog/src/safe_file.rs:1117-1120.
   same_file_strict (safe_file.rs:1043 compare_files, the `#[cfg(not(unix))]` branch) answers Ok(false) when the two
   lengths differ, before it opens either file, and errs on file index 0 only for files of equal length. That was the
   rule at the previous round (cda46cd). file_identity_strict opens every file and errs on index 0 whatever the
   length, and NamedFiles turns one such error on any named file into `unknown`, which counts every copy as named.
   Scenario: a library on a Windows share whose server reports file index 0 (the case a_zero_file_index_is_not_a_file_identity
   exists for). (a) profile.remove (remove_luts) of a LUT: at cda46cd its copy, whose length differs from the remaining
   profiles' files, was deleted (and on main it always was); now it stays on disk, unlisted in the `stayed` rows, so the
   command reports a clean removal and the file is an orphan. (b) Every re-import of a changed Look on that share keeps
   its replaced copy for good; with write_profile_copy now never reusing a name, a Look re-imported often enough walks
   <slug>.xmp .. <slug>_1000.xmp and then fails with "no free file name". The same happens on Unix only for hostile
   prefs, which is unchanged.
   Fix at the root: keep the length in the index for the unknown side. In NamedIdentities record, instead of a bool,
   the lengths of the named files whose identity can't be read (one metadata read each, which the identity read
   already does); in names(), a copy counts as named through that set only when its own length is in it, and a copy
   whose own identity errs is named only when its length equals some named file's. That is exactly same_file_strict's
   answer per pair, still one read per file. Test: needs a Windows zero-index volume, so unit-test the decision with
   an injected identity reader (or a cfg(test) hook like same_file_id's), asserting that an unknown named file of
   another length doesn't keep a copy and one of the same length does.

Nits
- crates/catalog/src/safe_file.rs:1121: the Windows key holds meta.len() although the comment says it's only there for
  ReFS index sharing; that's fine, but the identity of a file then changes when it's appended to between the two reads
  of one pass. Harmless here (copies aren't written during a cleanup); worth a line in the doc.
- The Windows branch of file_identity_strict wasn't compiled by the author (report says so) nor here.

Reply lines checked
- PRRT_kwDOU1ac_M7JK_X1: true. Index built lazily once per pass, each copy read once; the test fails with the
  per-pair loop (1200 reads vs bound 100) and also fails a half-fix that caches only the named side (~600 reads).
- PRRT_kwDOU1ac_M7JK_X2: true for all three writers; a_changed_import_never_overwrites_a_copy_unread_prefs_name
  covers XMP and .cube in one loop (an XMP-only fix fails it), the dcp test covers .dcp.
- The PR body sentences proposed in the author's report match the code.

Ordinary cases of the new never-replace rule, checked: unchanged text keeps its own copy without a write
(look_profiles.rs write_copy, own path returned); a changed Look alternates <slug>.xmp / <slug>_2.xmp as the old one
is removed after the save; a fresh .cube or .dcp id writes <slug>.ext unless an orphan sits there; case-insensitive
volumes see an existing other-case file as taken (conservative). No ordinary case regresses on Unix or macOS.

Out of scope follow-ups
- profile.deleteCamera deletes the copy without asking whether another camera profile entry names it
  (crates/engine/src/cmd/dcp_profiles.rs:180 delete, same on main): two entries naming one .dcp
  through a hand-edited prefs.json lose the file for the second. remove_luts now checks; the camera delete doesn't.
- LUT and .dcp copies are not recorded in unsaved_copies (only Looks' `written` are), so a copy written while
  prefs.json can't be read and never saved stays as an orphan (look_profiles.rs written vs lut_profiles.rs:678,
  dcp_profiles.rs:160). Better than the overwrite it replaces, and noted by the author.

Checks
Run here: cargo fmt --all --check (ok); cargo test -p lightcraft-engine --lib look_profiles|dcp|lut_profiles,
RUST_TEST_THREADS=2: 143 passed, 0 failed (includes the three new tests); cargo test -p lightcraft-catalog --lib
safe_file: 26 passed, 0 failed.
Not run: clippy, reverted-fix runs (the fail-without claims were checked by reading the tests against the old code,
not re-run), mcp and ui-egui tests, wasm check, any Windows or macOS build (the Windows branch of
file_identity_strict is uncompiled by anyone so far), cargo xtask ci.
