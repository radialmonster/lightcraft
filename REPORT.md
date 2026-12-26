# Report 6885-d2

Branch: claude/6885-d2, head 568df26482a0e25d31441e645fd9f1f89cb58cc5, base claude/6885-d1 bab3a6f651fe1b8038c3e9406688879f9038ea54 (PR head 7ce82b5382b25fc5fe98e12b04b6043c79350b7a plus the d1 commits). One commit.

## What changed (crates/engine/src/lightroom_catalog.rs)
1. Documentation: the AddedRecords doc comment had ended up above FileOnly; it is back on AddedRecords, and FileOnly keeps only its own line. Checked the other items the branch touches: merge_catalog_xmp had only a "Returns ..." line, so it now says what it does first; untouched_crop, XmpShape, FileOnly::of/stays, the test enum Older and SnapshotsFail read correctly. The StartState doc's overlong line is rewrapped and now says it holds the file-only mark.
2. File-only mark after a restore (the d1 follow-up). Root cause: StartState put back develop, import look, edit time, sidecar profile and kept, but not whether those settings are the file's alone, so after an untouched row the photo's file_only came from still_file_only as the first (edited) row left it (false). StartState now stores file_only when the record is made (true for a matching-bytes record, false for one made offline or a plain new record). AddedRecords::staged returns a Staged struct (photo, offline, restored_file_only: Some(mark) when it restored, None when it did not). The caller uses the restored mark when there is one, else still_file_only, so the mark follows what staged actually did, for an untouched or an edited row. FileOnly::stays then records it for the next row as before.

## Test
a_cached_xmp_only_row_doesnt_keep_the_files_other_sliders gains a fifth case, "same bytes, after an untouched row": a library photo with the same bytes, then three catalogue rows for the file (packet with Exposure -0.25, an untouched develop row, packet with Exposure -0.50). It checks the record is its own (two library photos), the packet's Exposure, and Contrast equal to the import look, not the sidecar's +30. Offline cases unchanged.
Reverted (restored mark ignored, still_file_only used): fails at tests.rs:710 "same bytes, after an untouched row: not the file's Contrast" (the report maps all three rows to one record). With the fix: passes.

## Checks
Run: cargo fmt --all --check ok; cargo clippy -p lightcraft-engine --lib --tests -- -D warnings ok; RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib -- lightroom: 229 passed.
Not run: full engine suite, wasm check, cargo xtask ci, other crates (the brief asked only for the lightroom tests, fmt and clippy).

## Replies (for all commits together)
PRRT_kwDOU1ac_M7JHm-o: Fixed: a row leaves the photo file-only unless it actually gave it develop settings (a packet with a develop part, mapped develop text, a changed untouched crop) or kept the library's edits; the cached-packet test has a case with a caption-only first row and a packet setting Exposure second.
PRRT_kwDOU1ac_M7JHm-s: Fixed: a matching-bytes original's new record is file-only, and that mark is kept with the state it was made with, so a later untouched row that puts the record back also restores the mark; the cached-packet test covers it alone and with three rows (edited, untouched, edited).
PRRT_kwDOU1ac_M7JIT8R: Added a "(catalog format 34)" section to What's New, written like the format 27 and 32 entries: the white balance read, older versions refused, the old files kept, the plain write while deferred, and the link to going back.
REVIEW: The metadata-only first row is fixed as in its thread, and a record put back to its start by an untouched row keeps its file-only mark for the rows after it. The cut-short import test also runs on an in-memory library whose upgrade is deferred at open; it checks the upgrade happens during the import, saves an edit queued before it, and that a log cut short keeps the import's records as one. The country-code split save stays as stated in the description.

## PR text
Title and body as in the d1 report (with its added format 34 sentence). No What's New change: the fix is inside the existing #3434 entry.

## Follow-ups
None found.
