# PR #6885, review round c1

Branch claude/6885-c1, head 682f8b75c, base = PR head 36808beab (one commit on top; not rebased, main not merged).

## Decisions

PRRT_kwDOU1ac_M7JDg8M (cached-XMP-only edit inherits file settings): real. Root cause: merge_catalog_xmp merged the
packet's partial develop patch onto whatever the photo had, which for a photo this import added (or an untouched
Local record) is its file sidecar's settings. Fix: when the record's settings come only from its file (and no earlier
row of this import staged it), a packet that carries develop settings starts from the photo's import look
(file_import_look). Test a_cached_xmp_only_row_doesnt_keep_the_files_other_sliders (new import and browsed record,
disjoint sliders: file Exposure+Contrast, packet Exposure only, no develop row).

PRRT_kwDOU1ac_M7JDg8P (interrupted save): real. The two steps were separate log records in one append, so a torn
tail could keep the file step alone. Fix: lightroom_job::commit_prepared folds the records the import queued (file
step then catalogue batch) into one Op::Batch record when nothing was written to the log in between. Test
a_catalog_import_cut_short_in_the_log_takes_the_catalog_develop_on_retry (on-disk library, last log record cut,
reopen, retry: catalogue Exposure, preservedExistingEdits 0). Residual: on a library still below catalog format 32,
a catalogue row that adds a country code makes prepare_coded_additions save (upgrade snapshot) between the steps; then
they are not one record. Listed as a follow-up.

PRRT_kwDOU1ac_M7JDg8S (old WB ops change classification on replay): real. Fix as asked: SetAsShotWb and SetSourceWb
get a serialized file_fact flag (serde default false, omitted when false). Only file_fact ops move the baseline; the
decode (media/session.rs) and Reload/Relink (cmd/convert.rs) emit it. Catalog format 34 (33 is taken on main by mask
effects; the table allows gaps and the constants check passes), needs_snapshot_for requires the upgrade before
journaling a file_fact op, format table, NEWEST_FIELDS and docs/catalog-persistence.md updated. Test
a_white_balance_read_classifies_a_browsed_record_alike_from_log_and_snapshot (an older build's record, parsed from
its JSON without the field, replays to the same classification as that build's snapshot; a new record replays to
untouched from log and snapshot). Test sites that build these ops got file_fact: false (their old meaning).

## Tests that fail without the fix (each fix disabled, run, restored)
- a_cached_xmp_only_row_doesnt_keep_the_files_other_sliders: fails (file's Contrast kept).
- a_catalog_import_cut_short_in_the_log_takes_the_catalog_develop_on_retry: fails (sidecar Exposure kept).
- a_white_balance_read_classifies_a_browsed_record_alike_from_log_and_snapshot: fails with PR-head semantics
  (baseline always follows): log reads back untouched, snapshot changed.

## Checks
Ran: cargo fmt --check (all); clippy -D warnings --all-targets for lightcraft-catalog and lightcraft-engine; catalog
lib tests (599 pass); engine lib tests filtered to lightroom, media::, recheck, negative, dcp, folder_metadata (539
pass) and to tests::import, tests::persist, import::, undo, journal, local (620 pass), RUST_TEST_THREADS=2;
cargo xtask wasm (pass, after installing the wasm32 target).
Not run: full engine suite, cargo xtask ci / --quick, mcp e2e and CLI tests, ui-egui tests, Windows CI.

## Follow-ups
- crates/engine/src/lightroom_catalog.rs (apply_prepared, prepare_coded_additions before the catalogue commit): on a
  library below format 32, a catalogue row adding a country code saves the file step before the catalogue step, so a
  crash there still leaves the file step alone. Pre-existing ordering; would need the upgrade taken before the file step.
- Format number 34 must stay above every format bump merged before this PR; renumber at merge if another takes 34.

## Replies
PRRT_kwDOU1ac_M7JDg8M: Fixed. When a photo's settings came only from its file (added by this import, or browsed and untouched), a cached packet that carries develop settings now starts from the photo's import look, so the file's other sliders are dropped. New test with disjoint file and packet sliders, no develop text, for a new import and a browsed record.

PRRT_kwDOU1ac_M7JDg8P: Fixed. The file step and the catalogue step now go to the library's log as one record, so a cut-short save keeps both or neither. New test cuts the last log record, reopens and retries: the catalogue's settings win, nothing reported preserved. Remaining gap: a pre-format-32 library upgrading for a country code mid-import; noted as a follow-up.

PRRT_kwDOU1ac_M7JDg8S: Fixed as suggested. The WB ops now carry an explicit file_fact flag (catalog format 34); only flagged ops move the baseline, and older records replay as before, matching their snapshots. Decode and Reload write the flag. New test compares old log and old snapshot states, and new ones.

## PR body (full, replaces the current one)
Fixes #3434

Importing a catalog now gives each photo the catalog's develop settings, not older ones saved in the photo's own file
(an XMP sidecar, a DNG's embedded XMP, a merged HDR DNG's). A photo counts as having edits of its own only when they
were made in the library: not when this import's file step read them from its file, and not when the photo was browsed
in Local and left unchanged. Such settings are not reported as preserved edits.

- The catalog's cached XMP packet, when a row has no usable develop text, also starts from the photo's import look,
  so a slider only the file set is not kept.
- The import's file step and catalog step are written to the library's log as one record, as they are one undo step:
  an interrupted save keeps both or neither, so a retry can't mistake the file's settings for library edits.
- An as-shot white balance the app reads from a raw (a decode or Reload) leaves a browsed photo untouched. The op says
  so (catalog format 34), so older records replay exactly as they were written and a library classifies a photo the
  same whether its log or its snapshot holds the change.

Tests: catalog import into a new library with sidecar, embedded and merged-DNG XMP; browsed photos untouched, edited,
online and offline; cached-XMP-only rows with disjoint sliders; a log cut after the import, then a retry; white
balance reads on browsed records from log and snapshot, old and new records.

Checks run: fmt, clippy -D warnings (catalog, engine), catalog lib tests, filtered engine lib tests (catalog import,
media, import, persist, undo, journal, Local), wasm check. Not run: the full engine suite, the full CI, MCP and CLI
end-to-end tests, Windows CI.
