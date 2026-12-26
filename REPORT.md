Review of claude/5352-r2 at 846826ea8 (one commit on upstream/main ed55d2f8d), for #5352.
Earlier review: claude/report-5352-review. PR text: claude/report-5352-r2.

Verdict: NOT CLEAN

The add-mode interrupted-import case (old finding 1), partial listings (2), FAT time shifts (3), the per-batch
write rate (4, half), A/B/A pruning and released-reservation stamps are settled as described. But the "taken"
flag is decided before the commit's own reconcile step, duplicates are never recorded (so copy-mode photos imported
before this change, or second copies, still come back after a delete for good), records can be lost at quit or
library switch, and prefs.json still grows without bound.

Findings, by severity

1. High: a file the commit turns into a failure is recorded as taken and never tried again, in any launch.
   import/commit.rs:1010 calls WatchBatch::stage on prepared.items before the loop, and stage (import/watch.rs:90)
   flags every PreparedItem::Ready as imported. The loop then runs batch.reconcile (commit.rs:899), which can turn a
   Ready into PreparedItem::Failed ("the converted output ... changed before import", invalid_generated_output) or
   into a Duplicate (ready_duplicate). complete_watched_copies (commit.rs:1206, watch.rs:128-137) still records the
   Failed one in autoImported. Scenario: Auto Import in copy mode with Convert to DNG, the generated DNG is touched
   between prepare and commit: the report lists it as failed, prefs.json records the source, and it is passed over
   at every later launch until the file itself changes. That breaks "no photo is ever skipped that was never
   imported".
   Fix: decide the flag after reconcile: collect the source paths in the Ready arm (and restored ones) of the commit
   loop and pass that set to complete_watched_copies, instead of matching on the pre-reconcile items in stage.

2. High: duplicates are never recorded, so deleted photos still come back in copy mode.
   watch.rs:90 records only Ready; a Duplicate is done for the session only (also restated in docs/whats-new.md).
   a) Upgrade: every watched file copied into the library by an earlier version is, at each launch, re-read and
      found a Duplicate of its copy (existing photo live), so it is never recorded. When the person later deletes
      that photo for good, the next launch imports it again: the bug #5352 reports, for every photo imported before
      this version, not "once for photos deleted before the first scan" as the PR text says.
   b) Same content under two names in the folder (IMG_1.jpg and "IMG_1 copy.jpg"): the second is a Duplicate;
      after the photo is deleted for good it comes back from the second name.
   c) Copy-mode records lost by finding 3 fall into the same hole: after restart they are Duplicates, unrecorded.
   Add mode is not affected (in-place paths are recorded from the catalog, cmd/library/import.rs:94-98).
   Fix: in the commit loop, record a Duplicate source when `existing` resolves to a photo of the library (live or in
   Recently Deleted: the library holds that content and the person decides its fate); keep only
   existing.is_none() / Failed / UnverifiedDngPath session-only. Add a test: copy mode, import, then drop the
   record (old-version prefs), reopen, scan, empty Recently Deleted, reopen, scan -> 0 photos.

3. Medium: records committed during a running import are lost at quit or library switch.
   Saving waits for watched_copies.idle() (import.rs:117-123, watch.rs:115-121). close_library (library.rs:1744-1746, reached at quit from apps/lightcraft/src/main.rs:305)
   and save_settings_before_switch (library.rs:1909) write prefs.json only if gps ownership was confirmed or an
   earlier write failed; neither looks at auto_imported_unsaved, and change_library then clears it
   (library.rs:1223-1224). Scenario: copy mode, 500 arrivals importing in batches of 8, quit (or switch library)
   halfway: the committed half is never written; by finding 2 they are then unrecorded duplicates for good, and a
   later delete-for-good brings them back. Also a crash loses everything since the last idle save (expected, but it
   lands in the same hole).
   Fix: treat auto_imported_unsaved like a pending prefs change in close_library and save_settings_before_switch
   (|| self.auto_imported_unsaved); with finding 2 fixed, a crash then costs only a re-read.

4. Medium: prefs.json does not stay small (old finding 4, only the write rate settled).
   The record is still in prefs.json (library.rs:581-584, ~120 bytes per file, 6 MB at 50,000 files, measured in
   the earlier review), and every other preference save (63 save_prefs call sites, on the UI thread) rewrites it:
   changing any preference in a library with a big watched folder costs ~36 ms per change. The brief's bar is
   "prefs.json stays small"; the PR lists it as a follow-up. Fix as before: own file in the library, written on
   finish_auto_import / idle scan only.

5. Low/Medium: blocking file-system calls on the UI thread on a flaky share.
   The app lists on a worker (frame.rs:220) precisely to keep network I/O off the UI thread, but the scan now runs
   symlink_metadata for every recorded file of the folder missing from the listing (import.rs:50-52, 64-66) on the UI
   thread. A partial listing from a share that is dropping is the case that triggers it: N stats against a dead SMB
   or NFS mount, each of which can block for the client timeout. Also, if the volume is unmounted between the
   worker's listing and the scan (macOS /Volumes/<share> vanishes), every stat says NotFound and all records of the
   folder are dropped, the partial-listing loss finding 2 of the earlier review was about.
   Fix: do the gone() stats in the worker with the listing (return the list of confirmed-gone paths), and prune only
   when the folder itself still stats as a directory.

Nits
- same_file (import.rs:41-47): on whole-second file systems other than FAT (ext3, HFS+, many SMB servers) a same-size
  replacement exactly N x 15 min later (+-2 s) is passed over. Listed by the author; a content hash in the record
  would close it.
- The prune compares Path::parent with the watched folder string (import.rs:65); a control/MCP listing that spells
  the folder differently (symlinked path, "./", different case on case-insensitive volumes) never prunes. Harmless
  (records only linger).
- docs/whats-new.md: "files that could not be read, duplicates ... are looked at again at the next launch" is
  accurate for the code, but read with finding 2 it documents the gap rather than a choice.

Out of scope follow-ups
- None beyond the PR's own list.

Tests and hygiene
- The new test covers interrupted add/copy imports, unreadable files, a partial listing and time shifts; it uses its
  own temp_dir names and no globals (safe at RUST_TEST_THREADS=2) and asserts relations. Nothing covers findings 1-3.
- No CRLF, no scratch files, no unrelated changes, no other vendors' names in new prose. Commit message matches the
  diff. PR text: "a photo deleted for good before that can come back once" understates finding 2a.
- Version numbers: none involved (prefs.json has no version; no process, look or cache version).

Checks run
- Reading of the diff and its callers (commit.rs reconcile/stage/complete, library.rs load/save/switch/close,
  ui-egui frame.rs and dialogs/import/task.rs).
- cargo test -p lightcraft-engine --lib auto_import, RUST_TEST_THREADS=2: 18 passed, 0 failed (includes both new tests).
Not run (per the brief: reading plus the auto_import tests only): revert runs of the new test, fmt, clippy, the full
engine and ui-egui suites, wasm check, xtask ci, real FAT / network-share / Windows / macOS runs. Findings 1-5 are
from reading, not reproduced.
