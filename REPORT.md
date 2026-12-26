# 6977-d6 report

Branch claude/6977-d6, head 72cbbeb4b8e7d5ae787c48d9c9762f798b109f9a, base b5a9a7d1870ca2d3f07fe90360297a9dde1060fe
(claude/6977-d5), one commit on top. No merge of main.

## Root cause (review 6977-d5 finding 1)
file_identity_strict answered Err for a file whose identity can't be read (Windows file index 0, a file that can't be
opened) without its length, and NamedFiles turned one such named file, or such a copy, into "keep every copy". The
per-pair same_file_strict answers false for two files of different lengths before it reads either identity, so the
index had lost that rule: on a volume without file ids no replaced copy was removed, and profile deletion kept the
copy silently. No deeper cause: the pair rule itself is unchanged and the index now reproduces it.

## Neighbour list
- safe_file::file_identity_strict: changed; now Ok(Some(FileIdentityRead { len, identity: io::Result })). Outer Err
  still means the metadata can't be read (fails against any file, as the pair comparison does). Only caller: NamedFiles.
- same_file_strict / compare_files: not affected (the rule being copied).
- remove_unnamed_copies (after any save that lands; unlocked or never-saved copies at close): changed; an Unsure copy
  stays, unlisted (this path reports nothing today).
- remove_luts (profile.deleteImported, profile.deleteGroup; desktop toast via ui-egui panels/profiles.rs copies_left):
  changed; an Unsure copy stays and is listed in `failed` with a reason. Command descriptions updated. The toast reads
  "Deleted, but a copy could not be removed from the library: <file>: it can't be told apart from a file another
  imported profile uses".
- profile.deleteCamera (dcp): not affected, it doesn't check other entries (review follow-up, unchanged).
- Unix: the identity never errs, so answers are unchanged there. wasm/other: a canonicalize failure now carries the
  length too (same rule).
- Windows identity key keeps meta.len(); doc line added (review nit): a file appended to between two reads has another
  identity, so compare while nothing writes.
- Copy writers, prefs_unread, unsaved/replaced copy lists, MCP/CLI result readers, undo: not affected (no data shape
  change beyond the extra `failed` rows, which they already read).

## What changed
- catalog safe_file: FileIdentityRead { len, identity }; the Windows branch builds the identity with the index-0 check
  inside it.
- engine lut_profiles: Identity { Missing, Known(id, len), Unknown(Option<len>) }; NamedIdentities keeps the known ids,
  all named lengths, the lengths of named files without an identity, and an unreadable flag. names() returns
  Use::{Named, Free, Unsure}: a copy with an identity is Unsure only when a named file without one has its length; a
  copy without one is Unsure only when some named file has its length; unreadable metadata on either side is Unsure.
  Still one read per file. A cfg(test) thread-local hook, without_file_ids(pick), makes chosen files read as having
  no identity (the injected identity reader).

## Tests (injected identity reader)
- tests::look_profiles::a_deleted_profiles_copy_without_a_file_id_goes_unless_a_kept_file_has_its_length
  (remove_luts via profile.deleteImported; each side without an identity, other and same length; `failed` lists the
  kept ones).
- tests::look_profiles::a_replaced_copy_without_a_file_id_goes_when_its_length_differs (remove_unnamed_copies via a
  re-import of a changed Look).
Against the old rule (any unknown keeps): both fail. Half-right versions tried, each fails at least one test:
H1 a copy without an id compared only with named files without an id; H2 any named file without an id keeps every
copy (bool); H3 a copy without an id always kept; H4 an Unsure copy kept but not reported. Fixed code restored and
rerun green.
safe_file::tests::a_file_identity_matches_the_strict_comparison adjusted to the new return type (asserts len too).

## Checks
Run: cargo fmt --all --check (ok); cargo clippy -p lightcraft-catalog -p lightcraft-engine --lib --tests -- -D warnings
(ok); engine lib tests filtered look_profiles|lut_profiles|dcp, RUST_TEST_THREADS=2: 145 passed, 0 failed; catalog
lib safe_file: 26 passed, 0 failed; cargo check --target wasm32-unknown-unknown -p lightcraft-catalog
-p lightcraft-engine (ok). Windows: rustup target add x86_64-pc-windows-gnu worked; cargo check --target
x86_64-pc-windows-gnu -p lightcraft-catalog and -p lightcraft-engine both ok (libraries only; the Windows branch of
file_identity_strict now compiles; tests not built or run for Windows).
Not run: full engine and catalog suites, mcp and ui-egui tests, cargo xtask ci, any Windows or macOS test run.

## Thread replies (report-6977-d5, corrected)
PRRT_kwDOU1ac_M7JK_X1: Fixed: the cleanup now reads each named file's identity and length once per pass (only when a copy isn't matched by its path) and each copy once. As the one-pair check does, two files of different lengths are different files even when either identity can't be read (a volume without file ids), so such a copy is still removed; one that can't be told apart stays, and profile deletion lists it in `failed`. Aliases still match. Profile deletion had the same per-pair check and uses the same index; a test counts the reads (1200 before, about 49 after, for 24 copies).
PRRT_kwDOU1ac_M7JK_X2: Fixed: every copy writer (XMP, .cube and .dcp) now takes the first name nothing in the Profiles folder has, so an existing copy is never replaced, with or without a copy of the profile's own. New tests import changed text first with unreadable preferences and check that the saved copies keep their bytes and are named again once the preferences can be read.

REVIEW: Both threads are fixed in two commits: an import never writes over an existing file in the Profiles folder (XMP, .cube, .dcp), and the replaced-copy cleanup reads each file once per pass while still telling files of different lengths apart where identities can't be read.

## PR body: sentences for the final state
"An import never writes over a file already in the Profiles folder: each new copy of an XMP profile, a .cube LUT or a .dcp camera profile takes the first free name (<slug>.xmp, then <slug>_2.xmp, ...). When the preferences couldn't be read at open, a changed version imported then gets a copy of its own, and the copy the saved preferences name keeps its bytes."
"The cleanup of replaced copies reads each file's identity and length once per pass rather than once per pair of copy and profile. Where a file's identity can't be read (a volume without file ids), a copy of another length than every file a profile uses is still removed; one that can't be told apart stays, and deleting a profile lists it among the copies that couldn't be removed."

## Follow-ups
- profile.deleteCamera deletes a .dcp copy without checking other entries (crates/engine/src/cmd/dcp_profiles.rs
  delete), from the review.
- LUT and .dcp copies aren't recorded in unsaved_copies (lut_profiles.rs import, dcp_profiles.rs import_files).
- write_profile_copy: free-name check vs rename race; the 1000-name limit with orphans (from report-6977-d5).
