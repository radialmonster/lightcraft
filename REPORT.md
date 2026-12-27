Reviewed: d7262dbb19611fb7bc4ac640cf0228f5396ca94d
Verdict: NOT CLEAN

Review of #5593 as a whole (claude/5593-d8) against merge base 076d19650 with upstream main.

Neighbour list (made before reading the author's report)
- library.import from dialog, CLI, control channel, MCP; Auto Import; Synchronize Folder; other-catalog import; importPreview (scan.rs); commit.rs existing_hashes / reconcile: must be byte-for-byte main.
- ImportOptions literals across the repo (pub(crate) field: any literal outside the engine crate would stop compiling, ..Default included); serde of ImportOptions (none).
- Export placement (Placer numbering) shared by every export: numbered_name / COPY_NUMBERS refactor.
- Edit In: own_copy / file_owner / reused_copy / is_edit_copy_name x copy states: unchanged, saved over (other size, same size), file gone (copy in library), trashed (file kept, file gone), virtual copies (master kept, relinked, removed for good), relinked, renamed, copied by hand, a record spelling the path another way (#6158), a folder reached through a link, demo photo with dir, PSD vs TIFF.
- Undo: merge_undo by commit count vs undo entries (import_finished folds its own steps; UNDO_LIMIT cap).
- Window's thread: menus/files.rs edit_in_inner runs photo.editExternal synchronously.
- wasm build of convert.rs; Windows/macOS same_file identity paths.
- Reply lines and What's New against the code.
Compared with the author's list: theirs misses the library-wide folder probe (finding 2) and treats the gone-file hand-over as a follow-up (finding 1).

Regression pass (whole diff against main)
- import/: cmd/library/import.rs sets new_by_content: false; job.rs: by_content = !false, so `.filter(|_| true)` and `true && ...` give main's exact by_hash; types.rs adds the field. Nothing else in import/ differs. Every ImportOptions literal is inside the engine crate and uses ..Default (or sets the field); not serialized. An ordinary import differs from main in nothing. (Answer to brief point 1: confirmed line by line.)
- export/place.rs: the loop now tries once(1).chain(2..1_000_000) and builds names with numbered_name: same names in the same order as main's 1..1_000_000 loop. No difference.
- Edit In, unchanged copy: reused as on main (now the master, not a virtual copy). Intended.
- Edit In, copy saved over: main opened the saved-over copy or failed; now the render is added. Intended (#4252).
- Edit In, unrelated photo (live or trashed) storing the render's content: main failed and could restore it first; now the render is added, the other untouched. Intended (#6114, #6115).
- is_edit_copy_name: main took any "<stem>-Edit*" in the folder by spelling, any extension; now export's own name or a numbered clash name, folder by identity. Intended.
- Copy renamed or relinked elsewhere holding the render's bytes: main failed ("could not be added"); now a second photo with the same bytes is added. Acceptable (better than a failure), noted.
- Copy whose file is gone (in library or trashed): as main, the render takes its vacant path and the OLD record is handed over (finding 1).
- Only trashed virtual copies at the vacant path (master removed for good): main restored the virtual copy; now refused, every time (finding 1, second symptom).
- Undo: one step for the whole Edit In. Checked: import is one Batch commit (commit.rs:1266) and stack.group one commit, so the commit count equals the undo entries pushed; the UNDO_LIMIT cap keeps n correct. No earlier user step is folded in.
- Error text when the render can't be added carries import's reason. Cosmetic.

Findings

1. (P2, data mix-up) A copy whose file is gone is handed over with another file's facts and its own develop settings. crates/engine/src/cmd/convert.rs:716-718 (own_copy takes a record whose path is the render itself) and :750-776 (reused_copy restores and returns it with no reload).
Scenario (probe run here, test probe_gone_copy_changed_edits, not committed): Edit In beach.png -> beach-Edit.tif (photo 2). The user sets exposure -2 on the copy in the library, then deletes beach-Edit.tif in the file manager (copy left in the library, or also moved to Recently Deleted). The user changes the original's exposure to +1.5 and runs Edit In again. Export writes the new render at the now free beach-Edit.tif, own_copy returns photo 2 because its path is the render, and Edit In hands photo 2 to the editor (restoring it from Recently Deleted in the trashed case). Result for both cases: handed PhotoId(2), "stored hash == file hash: false", copy exposure -2 kept. The library now shows the render through the old record: old content hash, old dimensions when the crop changed, and the old copy's -2 exposure applied on top of a render that already carries +1.5. The editor saves over that file and the record's stored facts never describe it.
Second symptom of the same placement: when the record at the vacant path is not this photo's copy (only trashed virtual copies left, master removed for good; test external_edit_again_reuses_the_master_never_its_virtual_copy, the Refused case), Edit In writes the render, finds a foreign record at its path, deletes the render and fails. The next Edit In picks the same vacant name again and fails again, every time, until Recently Deleted is emptied.
The author's report lists the first symptom as a follow-up "as on main". It is in code this pull request rewrote (own_copy/reused_copy are new), so under the review rules it is a finding.
Root-cause fix: the render must never be placed on a path a library record names (live or in Recently Deleted). Give export_batch for Edit In a Disk whose `exists` also answers true for every path a catalog record holds (by spelling and by fold_key), as commit 92626def6 of this pull request already did and the turn-round dropped. Then a record is never matched by path, own copies are matched only by bytes (own_copy's second half), a gone copy's record is left as it was (or Find Missing finds it), and the render is added beside it. If keeping the vacant-path reuse is wanted instead, reused_copy must reload that record from the render (Reload from Disk, which the maintainer allowed for records that pass the edit-copy name and folder test) and reset nothing else silently; the placement fix is simpler and also removes the repeated refusal. Test: the probe above (copy edited, file deleted, original's edits changed; in library and trashed) asserting the handed photo's stored hash equals its file's hash and that the old record is unchanged.

2. (P2, window's thread) Every Edit In probes the folder of every photo in the library. crates/engine/src/cmd/convert.rs:707 calls is_edit_copy_name for each non-local file photo, and is_edit_copy_name (convert.rs:791-794) tests the folder first: `p == Path::new(dir) || is_same_file(parent, dir)`, i.e. same_file_identity (two stats; on a volume without file ids, compare_files adds two more; on Windows it opens both folders) for every photo whose folder is not spelled exactly like the original's, before the cheap name test.
Measured here under strace (probe_edit_in_stats_whole_library, not committed): library of 200 photos in folder B, Edit In on one photo in folder A: 200 statx calls on folder B plus the matching stats of A inside the one Edit In; main makes none of these. A 100k-photo library makes 200k+ file system calls per photo edited (up to 50 per command) on the window's thread (menus/files.rs:299 runs photo.editExternal synchronously); folders on a sleeping NAS or an unplugged drive make each one slow. The author's report ("Reads": "first Edit In: 1 stat", "own_copy stats each of the photo's own copy files") is not true of this head.
Fix: test the file name first (matches_export_name, pure string), and only for the few records that pass, the folder identity; stat `dir` once, not per record.

Root cause
- #4252 (Edit In fails or opens the saved-over copy): cause is that Edit In took import's duplicate verdict, which answers from stored content hashes, as the answer to "is one of my copies this render". The fix removes it at that place: own_copy compares file bytes of this photo's own copies, and the render is imported with an option that keeps every stored hash out of the decision. It is one internal option read at one place, not a per-case special list; import for everyone else is main's. Probed another path to the same fault: a copy renamed or relinked by hand, a saved-over copy of the same size, a third Edit In after a saved-over second copy, a trashed saved-over copy: none reaches the old failure. Settled at its root.
- #6114 / #6115 and the maintainer's P2 (unrelated stale record reloaded / restored): cause was the same import verdict plus a reload/restore of whatever import named. Edit In now reloads nothing and restores only a record that own_copy picked; an unrelated record with a stale hash cannot be reached any more. Settled at its root.
- The same class of fault survives on one path: a record is still taken as describing a file because of the PATH alone (the render placed on a path a record names). That is finding 1; the content-hash fix doesn't reach it, so the gone-copy case keeps a record whose facts are not its file's. Fix at the placement as above.
- Undo merge: commit-count based, the same pattern as import_finished; not a symptom fix.

What wanikhawar asked (brief point 3)
- 12-26 P2: settled (no reload of any record; external_edit_leaves_every_photo_that_once_held_the_render_as_it_was covers a readable unrelated stale match left intact while Edit In succeeds).
- PRRT_kwDOU1ac_M7JQY_E: the warning and the restored notice no longer exist; the pull request no longer touches crates/ui-egui. The author's reply line is true.
- #4252, #6114, #6115 as described in the review: met, except the gone-copy hand-over (finding 1), which is the same "record that is not the file" mix-up #6115 is about.

Nits
- docs/whats-new.md:34 is 169 characters; the rest of the file wraps near 118.
- own_copy reads every same-size own copy in full (newest first) plus the render: with uncompressed 16-bit TIFFs every saved-over copy of an unchanged crop has the same size, so the reads grow with the number of copies. A size+mtime memo or handing the hash to import's probe would cut it (the author lists half of this).
- The author's report says the fix commit was force-pushed to the new branch. Reported by them; noted.

Out of scope
- none beyond the above.

Checks run (head d7262dbb1, RUST_TEST_THREADS=2)
- cargo fmt --all -- --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: clean.
- cargo check -p lightcraft-engine --target wasm32-unknown-unknown: builds.
- lightcraft-engine lib tests with filters external_edit (16 passed), tests::import:: (269 passed), tests::xmp:: (112 passed incl. 2 probes), convert (75 passed).
- Revert run: without `req.opts.new_by_content = true` (convert.rs:673) 5 external_edit tests fail (saved_over, unrelated_same_bytes, virtual copy, link folder, twelve).
- Probes (local only, not pushed): probe_gone_copy_changed_edits (finding 1), probe_edit_in_stats_whole_library under strace (finding 2).
Not run: full engine suite, ui-egui tests (crate unchanged), MCP and CLI end-to-end tests, the app, Windows and macOS.
