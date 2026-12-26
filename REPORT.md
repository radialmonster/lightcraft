# 6977-d5 report

Branch claude/6977-d5, head b5a9a7d1870ca2d3f07fe90360297a9dde1060fe, base 2eeef514f95b96de5c3792a058dcd4c80e63734d (PR #6977 head, fix/issue-5769), one commit on top. No merge of main.

## Root causes
- PRRT_kwDOU1ac_M7JK_X2 (valid): every copy writer (XMP Looks in look_profiles::write_copy, .cube in
  lut_profiles::import, .dcp in dcp_profiles::import_files) wrote to the id's base name with an atomic rename
  whenever the profile had no copy of its own. With prefs.json unreadable at open, the session knows no saved
  profile, mints the same id, and replaced the copy the unread prefs name. Same mistake in all three writers.
- PRRT_kwDOU1ac_M7JK_X1 (valid): named_by_a_profile ran same_file_strict (two metadata reads) for every pair of
  replaced copy and named profile file, in both remove_unnamed_copies and remove_luts.

## What changed
- lut_profiles::write_profile_copy now takes the folder, stem and extension and writes under the first name nothing
  in the Profiles folder has (<slug>.ext, <slug>_2.ext ... <slug>_1000.ext); an existing entry is never replaced,
  whether or not the profile had a copy. A lookup error other than not-found fails that file. All three writers use
  it; look_profiles' own candidate loop and MAX_COPY_NAMES moved there.
- New catalog safe_file::file_identity_strict (device+inode on Unix; volume serial, file index, length on Windows;
  resolved lower-case path elsewhere), Err where same_file_strict is Err, plus a thread-local read counter
  identity_reads_on_this_thread (like syncs_on_this_thread).
- lut_profiles::NamedFiles: path set plus an identity index built lazily, once per pass (only if some copy isn't
  matched by its path). An unknown identity of any named file or of the copy keeps the copy; aliases still match.
  Used by remove_unnamed_copies and remove_luts (the second place with the same per-pair reads).
- docs/xmp-interop.md: copy naming sentence. docs/whats-new.md: one bullet in the existing #5769 section.

## Tests (each run with its fix reverted)
- tests::look_profiles::a_changed_import_never_overwrites_a_copy_unread_prefs_name (XMP and .cube, unread prefs,
  changed text first, then reopen readable): fails reverted ("the changed version has a copy of its own").
- tests::dcp::a_camera_profile_imported_while_the_prefs_are_unread_never_overwrites_a_saved_copy: fails reverted.
- tests::look_profiles::a_cleanup_reads_each_file_once (24 replaced copies, one alias kept): fails reverted with
  "1200 reads for 24 copies" (bound 100).
- safe_file::tests::a_file_identity_matches_the_strict_comparison (hard link, .. spelling, other file, missing,
  under a file, unqueryable): new helper, no revert.
- Adjusted, not weakened: dcp::a_profile_that_cannot_be_copied_fails_on_its_own and
  look_profiles::a_copy_that_cant_be_written_fails_that_file_only planted a folder at the copy's base name to make
  the write fail; the copy now takes the next name, so they plant folders at every name it may take. Same assertions.
  Reverts were local edits (X2: treat an existing name as free; X1: restore the per-pair loop), not committed.

## Checks
Run: cargo fmt --check (ok); cargo clippy -p lightcraft-catalog -p lightcraft-engine --lib --tests -- -D warnings
(ok); cargo test -p lightcraft-catalog -p lightcraft-engine --lib filtered
look_profiles|lut_profiles|dcp|cube|safe_file::|profile, RUST_TEST_THREADS=2: 29 + 288 passed, 0 failed;
cargo check --target wasm32-unknown-unknown -p lightcraft-catalog -p lightcraft-engine (ok; warnings only in
untouched files).
Not run: full engine and catalog suites, mcp and ui-egui tests (untouched), cargo xtask ci, Windows/macOS builds
(the Windows branch of file_identity_strict was not compiled here).

## Thread replies
PRRT_kwDOU1ac_M7JK_X1: Fixed: the cleanup now builds the named files' identities once per pass (only when a copy isn't matched by its path) and reads each copy once; an unknown identity still keeps the copy, and aliases still match. Profile deletion had the same per-pair check and now uses the same index; a test counts the reads (1200 before, about 49 after, for 24 copies).
PRRT_kwDOU1ac_M7JK_X2: Fixed: every copy writer (XMP, .cube and .dcp) now takes the first name nothing in the Profiles folder has, so an existing copy is never replaced, with or without a copy of the profile's own. New tests import changed text first with unreadable preferences and check that the saved copies keep their bytes and are named again once the preferences can be read.

REVIEW: Both new threads are fixed in one commit: an import never writes over an existing file in the Profiles folder (XMP, .cube, .dcp), and the replaced-copy cleanup reads each file once per pass.

## PR body: sentences to add
After the paragraph about keeping copies while prefs.json couldn't be read:
"An import never writes over a file already in the Profiles folder: each new copy of an XMP profile, a .cube LUT or a .dcp camera profile takes the first free name (<slug>.xmp, then <slug>_2.xmp, ...). When the preferences couldn't be read at open, a changed version imported then gets a copy of its own, and the copy the saved preferences name keeps its bytes."
"The cleanup of replaced copies reads each file's identity once per pass rather than once per pair of copy and profile."

## Follow-ups
- crates/engine/src/cmd/lut_profiles.rs write_profile_copy: the free-name check and the atomic rename are two steps;
  a file created under that name in between (another process on an unlocked library) is still replaced. A
  no-replace publish (safe_file::write_new_unique) would close it but refuses Windows volumes without file ids.
- Orphaned copies (a file left after its profile was removed outside the app) push new copies to _2, _3 ...; after
  1000 for one slug, that profile's import fails with "no free file name".
