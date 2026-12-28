Reviewed: 797527eef25c104a44f4c5397d58a3427b0fb97b
Verdict: CLEAN

Pull request #5593 (Edit In), FINISH NOW scope: only commit 797527eef since the d10 review (head aa5736c2c), answering thread PRRT_kwDOU1ac_M7Jf9Px (case-sensitive volume: Beach.png and beach.png, Beach-Edit.tif offered to the second photo). No author's report for this step; judged from the code.

Neighbour list (direct callers of the changed lines)
- edit_copy_records (convert.rs:711) is called only by edit_copy (convert.rs:665) and its unit test (convert.rs:1564). The `same` callback is now is_same_file (convert.rs:799: exact string or Disk::native().same_file, i.e. device+inode on Unix, file id then canonical path on Windows).
- export_spelling (export/place.rs:202) has no other caller. No cfg(windows/macos/wasm32) uses of either (plain search).
- Owner feeds own_copy (convert.rs:753) only; the held-name set (convert.rs:666) still takes every record, so numbering is unchanged.

Findings
None.

Root cause
Edit In matched candidate copies by a name folded for case and Unicode form, which is right for reserving names but says nothing about which file a name is on a disk that tells case apart. The commit keeps the folded match for holding names and, for the copy to open, requires the export's exact spelling or a disk identity check that the record's spelling and the export's spelling are one file. That is the property in question (is this the file export would have written for this photo), asked of the disk, not a new special case; a second path (numbered copies, Unicode forms, trashed copies) goes through the same test.

Cases checked (code reading plus tests)
- Case-sensitive volume: Beach-Edit.tif (Beach.png's) gets owner None for beach.png; beach.png's render is numbered (beach-Edit-2.tif) and its own copy, exactly spelled, is reused next time (new xmp test).
- Case-folding volume (APFS/NTFS default): the other spelling is the same inode/file id, so the record stays a candidate; bytes still decide. Covered only by the mocked callback in the unit test; the xmp test returns early there.
- Unicode form (NFC vs NFD): export_spelling folds both, then the disk decides: same file on APFS, two names on ext4 (owner None, correct).
- Numbered copies: BEACH-edit-3.TIF maps to beach-Edit-3.tif; "-03" folds differently from "-3" and is not proven (no owner): harmless.
- Recently Deleted copy: kept as candidate when exactly spelled or proven; restored only when bytes match, as before.
- Browsed in Local: owner already None before this commit; unchanged.
- Missing copy file in another case: stat fails, owner None; it could never match bytes anyway, and its name stays held.
- Cost: two stats per record whose name passes the folded test but not the exact one; zero for exactly spelled or unrelated names.

Regression pass (this commit, vs aa5736c2c)
- Record name equal to export spelling (or its exact numbered form): unchanged.
- Record name differing only in case/Unicode form: before a candidate always; now only when the disk says same file. Intended by the thread.

New issues
None blocking. Note: after a case-only rename of an original on a case-sensitive volume (Beach.png -> beach.png), its older copy Beach-Edit.tif is no longer reused; Edit In makes beach-Edit-2.tif instead. Nothing lost; main reused it on bytes alone.

Notes
- convert.rs:650 doc line is past the usual width (fmt does not wrap comments).
- The case-folding branch is proven only by the mock; a real-disk test would need a case-insensitive temp volume.

Reply for thread PRRT_kwDOU1ac_M7Jf9Px
Fixed in 797527eef: the folded comparison still reserves names, but a record is a copy to reopen only when its file name is this photo's exact export spelling (or numbered form) or the disk reports that spelling and the record's path as the same file; on a case-sensitive volume Beach-Edit.tif is never handed to beach.png, which gets beach-Edit-2.tif (test external_edit_never_reuses_a_copy_whose_name_only_matches_in_another_case).

Sentence for the pull request text
Edit In reopens an existing copy only when its name is this photo's own export spelling or the disk proves both spellings are one file, so on case-sensitive volumes a photo never takes over another photo's copy.

Checks run (head 797527eef, RUST_TEST_THREADS=2, Linux, case-sensitive /tmp)
- cargo fmt --all --check: clean.
- cargo +stable clippy -p lightcraft-engine --all-targets -- -D warnings, rustc 1.101.0 (after rustup update stable): clean.
- cargo test -p lightcraft-engine --lib -- external_edit edit_copy: 22 passed.
- Revert (convert.rs, export.rs, place.rs at aa5736c2c, new xmp test kept): external_edit_never_reuses_a_copy_whose_name_only_matches_in_another_case fails (beach.png handed Beach-Edit.tif, id 2).
- Exact-spelling-only variant (export_spelling branch removed): edit_copy_records_ask_the_disk_only_about_records_with_an_edit_copy_name fails (folded-but-proven copy lost); the xmp test passes, as expected on a case-sensitive disk.
- No CRLF; no scratch files; no other vendors' names in new prose.
Not run: wasm32 check, full engine suite, ui-egui/CLI end-to-end tests, the app, Windows and macOS builds, a case-insensitive volume.
