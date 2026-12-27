Reviewed: 731c0abe26aa80de59a8a7a6574ab1d259d5eb6b
Verdict: NOT CLEAN

Scope: root-cause check only, over the pull request's own commits (merge base ee3ec8a06 to the head; what it merged from main left out). No code changed.

Root cause

How I found the cause (before reading the pull request text): Edit In writes the render and imports it. Import decides "duplicate" by the content hash the library stored when it last read each photo's file (import/commit.rs:811 existing_hashes, :1007; import/job.rs:1079-1090 for the preview index). Once an editor saves over the last edit copy, that stored hash is stale: the file holds other bytes, but import still says the new render is a duplicate of that photo, so nothing is added. The cause is in import: a content match against a photo in the library is never checked against the file the photo stands for. Main already checks exactly this for photos in Recently Deleted (commit.rs:288 has_verified_content, :297 trashed_file_differs, using restore_stamp so an unchanged file is not read again); only the in-library branch trusts the hash blindly.

Fix by fix:

1. Render taken for a duplicate of a copy changed behind a stale hash (the main fix). SYMPTOM FIX. The pull request leaves import's rule as it is and works around it in one caller: Edit In reads the matched file itself (convert.rs:887 prove_match), then imports again with a hand-built exclusion list (staleContent, new import option import/types.rs:99, filtered at commit.rs:711, :746, :811 and job.rs:1081), in a retry loop capped at MAX_STALE_MATCHES = 8 (convert.rs:635, :730-795), which turns a ninth stale match into an error ("more than 8 library photos hold its content", convert.rs:742-756). Each sign REVIEW.md lists is here: a new option, a special case at one caller, a retry, and a limit.
   Same fault by another path, on the head: File > Import (or library.import, or Auto Import of a watched folder) of any file whose bytes equal the stored hash of a library photo whose file was since saved over. Example: import scan.tif, edit it in place with Open Original in an outside editor, later import the untouched scan from a backup folder. Import reports it as a duplicate of scan.tif and adds nothing, although no photo in the library holds those bytes any more. staleContent is empty on that path (import.rs:135 reads it only from the request; only Edit In sends it), so the head behaves as before. Probe not built (the first build takes about 35 minutes here); the evidence is the code path above: commit.rs:1004-1008 takes the index hit as `existing` with no file check when staleContent is empty.
   Fix at the cause: in import, a content match against an in-library photo with a file counts only when that file still holds the hash, checked the way the trashed branch already checks it (restore_stamp first, a read only when the stamp is unknown or changed, so a card imported twice is not read twice). A match that fails the check is not a duplicate: the file is added, and the stale photo is reported in the import result (so Edit In, and any other caller, can Reload from Disk its own copy). Then Edit In needs no staleContent, no loop and no limit of 8; prove_match keeps only the name/folder rule for reuse and reload. The same check belongs in the preview index (job.rs:1079-1090), so Import's preview does not mark the file as already imported.

2. Render placed at a path a library record holds (convert.rs:696-705, held map and Disk.exists override). Root cause fix. Import matches a record by its path, and a file reappearing at a missing photo's path is meant to relink that photo (an offline volume coming back). So the fault is in where Edit In places a new file, and the placement rule is the right place. Tried another path: plain export to a folder does not import its output, so it cannot reach this.

3. Reuse proved by name and folder only, never by stack or bytes alone (prove_match, is_edit_copy_name using export's own matches_export_name, export/place.rs). Root cause fix: the name rule is shared with export's placement (COPY_NUMBERS, numbered_name), so the two cannot drift; the folder is compared by file identity, not by spelling.

4. Reload only the photo's own edit copy, only after the render is in the library, and one undo step (convert.rs:800-815, merge_undo in edit_external). Sound in itself, but it exists to clean up after fix 1: with import reporting a stale match, the reload would follow from that report instead of from Edit In's own read.

5. Warnings carried in the result and the error (with_warnings, push_failure, the toast in ui-egui menus/files.rs). Reporting, not a fault fix; fine.

Findings

1 (blocking). crates/engine/src/cmd/convert.rs:730-795 with crates/engine/src/import/commit.rs:1004-1008. Symptom fix: import trusts a stale stored hash for photos in the library; the pull request routes around it for Edit In only, with an option, a retry loop and a limit of 8. Scenario: Import a file equal to the old bytes of a photo saved over in an outside editor; it is refused as a duplicate on the head as on main. Fix at the cause as described under 1 above, and drop staleContent and MAX_STALE_MATCHES.

Checks run: read the full diff ee3ec8a06..731c0abe2 (12 files) and the import paths it touches on the head. Not run: no build, no tests, no fmt, clippy or wasm check (read-only root-cause pass; no probe built, see above).
