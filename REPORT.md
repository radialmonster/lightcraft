# Report 6885-d1

Branch: claude/6885-d1, head bab3a6f651fe1b8038c3e9406688879f9038ea54, on PR head 7ce82b5382b25fc5fe98e12b04b6043c79350b7a.
Note: three commits, not one (bc567c9a3 the fix, c279edd1e a test fix, bab3a6f65 a clippy complexity refactor). They were pushed one by one and I did not force-push to squash them. Squash when merging.

## What changed, per finding

1. Metadata-only first row (thread PRRT_kwDOU1ac_M7JHm-o and the maintainer's P2). Root cause: `file_only` was cleared whenever an earlier row had staged the photo in `planned`, even if that row brought no develop settings. Fix in crates/engine/src/lightroom_catalog.rs: a set `still_file_only` holds the staged photos whose settings are still only their own file's. A row removes the photo from the set when its packet had a develop part, when its mapped develop text applied, when an untouched row's crop changed, or when the library's edits are kept. Rows with only metadata leave it in the set. A later row reads `file_only` from this set, for library photos and for records staged by an earlier row (`FileOnly::of` / `FileOnly::stays`). `merge_catalog_xmp` now also returns whether the packet brought settings, and `untouched_crop` returns whether it changed the crop.
2. Matching-bytes original (thread PRRT_kwDOU1ac_M7JHm-s). Root cause: the branch for an original whose bytes match another photo (`start_from_file`) never set `file_only`, so the packet merged on top of the sidecar's settings. Fix: `file_only = true` after `start_from_file`. The record is new, so its settings come only from the import defaults and its file.
3. Format 34 in What's New (thread PRRT_kwDOU1ac_M7JIT8R). Added a "(catalog format 34)" section to docs/whats-new.md, written like the format 27 and 32 entries. It says a white balance read no longer counts a browsed photo as changed, that older versions cannot open a library upgraded to format 34, that the old files are kept, that a deferred upgrade saves the read as a plain write, and it links to going-back-to-an-older-version.
4. Deferred-upgrade fixture (maintainer review body). `a_catalog_import_cut_short_in_the_log_takes_the_catalog_develop_on_retry` now runs three libraries: this build's format, format 30 upgraded at open, and format 30 in an in-memory store (`SnapshotsFail`) whose snapshots fail at open, so the upgrade is really deferred. The test checks that the upgrade waits before the import. It queues an edit, lets snapshots work again, and imports with a country-code metadata preset. It then checks that the upgrade happened and that the journal's seq moved during the import, which means the queued edit was flushed. Then it drops the log's last record, reopens and imports again. Expected: the catalogue's Exposure, 0 preserved, the country code, and the queued edit.

Tests: `a_cached_xmp_only_row_doesnt_keep_the_files_other_sliders` now covers four cases: new, browsed, same bytes (a library photo imported first with the same content hash) and after a caption row (two catalogue rows for one file, the first with a caption-only packet, the second with a packet setting Exposure). The probe now gives every file the same content hash. Without that, the same-bytes case never reached the matching-bytes branch, which I confirmed with a debug print.

## Fail without the fix (run reverted)
- Without `file_only = true` in the matching-bytes branch, the cached-packet test fails on "same bytes: not the file's Contrast".
- With the old `!planned.contains_key` rule, the cached-packet test fails at the Contrast assertion. The same-bytes case passed in that run, so this is the caption-row case.
- With the log0/saved0 reset in lightroom_job.rs removed, the cut-short test fails at its retry Exposure assertion (tests.rs:860). The no-upgrade and upgraded-at-open libraries do not save during the import, so the reset does not affect them, and the failure is the deferred library.
All of these were restored and pass.

## Checks
Run:
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-engine --lib --tests -D warnings: ok. The first run failed on the cognitive complexity of apply_prepared (32/30). Fixed by moving the new branches into the `FileOnly` helpers, with no allow attribute.
- cargo test -p lightcraft-engine --lib -- lightroom (RUST_TEST_THREADS=2): 229 passed.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: ok. Its one warning, an unused import in face_download.rs:16, is pre-existing.
Not run: the full engine suite, cargo xtask ci, the other crates, and real external catalogs.

## Thread replies
PRRT_kwDOU1ac_M7JHm-o: Fixed: a row now leaves the photo file-only unless it actually gave it develop settings (a packet with a develop part, mapped develop text, a changed untouched crop) or kept the library's edits. The cached-packet test gains a native case with a caption-only first row and a packet setting Exposure second.
PRRT_kwDOU1ac_M7JHm-s: Fixed: the matching-bytes branch sets file_only after start_from_file, since the record is new. The cached-packet test gains a case where the library already holds a photo with the same content hash.
PRRT_kwDOU1ac_M7JIT8R: Added a "(catalog format 34)" section to What's New, written like the format 27 and 32 entries: the white balance read, older versions refused, the old files kept, the plain write while deferred, and the link to going back.
REVIEW: The metadata-only first row is fixed as in its thread. The cut-short import test now also runs on an in-memory library whose upgrade is deferred at open (its snapshots fail). It checks that the upgrade happens during the import and saves an edit queued before it, and that a log cut short still keeps the import's records as one. The country-code split save stays as stated in the description.

## PR text
Title unchanged. Add to the body: "Catalog format 34: main now also uses format 34 for another change; whichever of the two merges later takes the next number." Upstream main has VERSION 34 (STATED_DEFAULTS_FORMAT_VERSION), so this branch conflicts there. I did not merge, as the brief says.

## Follow-ups
- crates/engine/src/lightroom_catalog.rs, AddedRecords::staged: an untouched later row restores a staged record to the state it was made with, which is file-only for a matching-bytes record. `still_file_only` is not set back in that case. Scenario: three rows for one matching-bytes original (edited packet, untouched, edited packet). The third packet merges onto the sidecar's settings. Rare; not fixed here.
