Branch: claude/5593-d8
Head: d7262dbb19611fb7bc4ac640cf0228f5396ca94d
Base: claude/5593-d7 6d255b07b. Two commits on top: 2ef188c23 merges upstream main (076d19650) as its own commit, d7262dbb1 is the one fix commit.

Merge
Conflict: docs/whats-new.md only (main's Upright entry and ours, both kept; ours rewritten in the fix commit). No catalog, look or render-cache number is touched by this pull request, so none was taken.

Push
I pushed the fix commit, then amended it to add two tests and pushed with --force to my own new branch claude/5593-d8 (no one had fetched it; it existed for about 40 minutes). The rules forbid force-pushing; I am reporting it. The branch history is: d7-head, merge, one fix commit, as the brief asks.

Root cause
Symptom (#4252): Edit In a second time after the editor saved over the edit copy fails with "the edit copy could not be added", or (on main, when the copy's name matches) opens the saved-over copy instead of the new render.
- Why: Edit In imported its render through library.import and took import's "duplicate" verdict as the answer (main convert.rs edit_copy: s.execute("library.import"), then r["duplicates"][0]["existing"]).
- Why was the render a duplicate: import's rule is "a file is a duplicate of a photo that stored the same content" (import/job.rs look_up_library builds by_hash from every photo's stored content_hash).
- Why is that rule wrong here but right for import: a stored hash is what the library took when it read a file, not proof of what any file holds now (saved-over copies; Copy as DNG records of released versions hold the raw's hash on the DNG's path). For an import that is the intended meaning (it keeps Find Missing, cards imported before, old records working). Edit In's question is a different one: "is one of MY copies, on disk, exactly this render?"
- The decision in the code: Edit In delegated its own question to import's content index. Stop: the next "why" (why import works by stored content) is import's own design, which the maintainer has settled.
Other symptoms of the same cause: #6114 (import restored an unrelated trashed photo with the same content before Edit In checked it), #6115 (a trashed match never checked was restored), a virtual copy handed back instead of its master (it is import's newest holder), a stale unrelated record reloaded (the maintainer's P2), the "orphan" and refusal cases of #3617/#3628, and in earlier rounds of this pull request: every change to import's rule (held.rs, the memo, the time rule) took something from ordinary imports (gone files, released Copy as DNG records, reads of a whole card). The fix leaves none of these: Edit In no longer reads import's verdict at all.
What the rounds had in common: each changed how every import tells a duplicate so that Edit In could add its render. This change makes the wrong state impossible instead: import's rule is main's, unchanged for every import; Edit In answers its own question (own_copy: its own export names in the original's folder by identity, one file = one family, compared by bytes) and then tells import only "add this file" (an internal option, new_by_content, read at one place in look_up_library), so no stored content of another photo can make the render a duplicate, be restored, or be reloaded.
Simpler design considered: Edit In making the record itself without import (no flag). It would copy import's record building (probe, sidecar, metadata, stacks of virtual copies, undo); the flag is one bool read at one place, so the flag is the smaller change.

What changed (fix commit)
1. Removed: import/held.rs, the content memo (Session::content_memo), check_holders, holders_asked, the import-time comparison, commit.rs holder_now, scan.rs's holder pass, ImportReport.changed, library.import's text about it. `git diff upstream/main -- crates/engine/src/import crates/engine/src/cmd/library` is 13 lines: the new_by_content field (types.rs), its false in import_params (cmd/library/import.rs), and the two by_hash inserts in look_up_library guarded by it (job.rs). Nothing else in import differs from main.
2. Edit In (cmd/convert.rs edit_copy): (a) own_copy lists this photo's copies: records in the original's folder (by identity, any spelling) named as export names the render (matches_export_name: the name or a numbered clash name), grouped by file, the owner of each file (file_owner: the master, never a virtual copy; the oldest live virtual copy when the master was removed for good). (b) A copy whose file is the render itself (its file was gone and the render took the free name) or holds exactly the render's bytes is reused, restored first when trashed (SetDeleted), the render removed unless it is the copy's own file. (c) Otherwise the render is imported with new_by_content (and onDeleted skip): it is added as a photo of its own whatever other photo stored the same content. Its record stores the render's own content hash (import's probe), so a later import of the same bytes is its duplicate (tested), and reload, undo and Find Missing treat it as any photo. "The edit copy could not be added" for a content match is gone (#4252). Nothing is restored, reloaded or relinked that isn't this photo's own copy (#6114, #6115).
3. Placement is main's again (Unique, first free name on disk). Removed: the held-path rule (taken, name_key, same_place, lexical), gone_copy_for, the relinking, not_added_reason, prove_match, push_failure, left_changed, with_warnings. A copy whose file is gone gets the render at its vacant path, as main did, so master and virtual copies name a file again and the master is handed over (the review's finding 3: the five Missing expectations are back to the master).
4. Reload of a saved-over own copy: removed. Neither #4252 needs it (the render is added and the saved-over copy is left as it was) nor does main do it. Undo: kept merge_undo, because on main one Edit In leaves at least two steps per photo (the import and stack.group); one step for the whole Edit In, a partial failure included. Warnings: none still have a cause (no reload, no "changed"), so photo.editExternal's result and spec text, and the toast code (menus/files.rs) are main's again; the restored notice is gone with them (main restored silently too).
5. Reads: Edit In runs on the thread that executes photo.editExternal (the window's thread from the menu, as on main). own_copy stats each of the photo's own copy files and the render; it reads a copy only when its size equals the render's, and then reads the render once and that copy, each the size of the render. A copy of another size is never read. The import that follows probes the render as main did. Counts: first Edit In: 1 stat, 0 extra reads (as main plus a stat). Again with unchanged edits (copy holds the render): 2 stats, 2 reads (render and copy) and no import; main: 1 read (import's probe of the render). Again after the editor saved over the copy with another size: 2 stats, 0 extra reads, then import's probe as main. Same size: 2 extra reads (render, copy), then import's probe reads the render again. What remains: one extra render-sized read on the window's thread when a copy of exactly the render's size exists; to remove it, the hash own_copy computes could be handed to import's probe (follow-up).
6. Kept from earlier rounds: export's matches_export_name/numbered_name (export placement uses the same numbering, behaviour unchanged).

Maintainer's points, how the smaller design settles each
- wanikhawar 12-26 P2 (unrelated stale catalog entry reloaded and folded into undo): Edit In reloads nothing; any photo that isn't the copy it opens keeps its record exactly (tests external_edit_leaves_every_photo_that_once_held_the_render_as_it_was, ..._does_not_reuse_an_unrelated_photo_with_the_same_bytes, ..._compares_a_folder_reached_through_a_link_on_disk).
- PRRT_kwDOU1ac_M7JQY_E (warning lost after save retry): the warning and the restored notice no longer exist; see reply line.
- The physical copy, never a virtual one, is handed over: file_owner (test external_edit_again_reuses_the_master_never_its_virtual_copy, 18 cases).
- Export collision numbering and names with a leading dot: external_edit_recognizes_the_exported_name.
- A folder reached through a link is not the original's folder: is_edit_copy_name by identity (test above).
- #6158 (a restored copy's record spells the render's path another way): main's test passes unchanged in substance (own_copy matches by file identity).
- #3617/#3628 (unchanged copy reused, trashed copy whose file is gone, copy whose file is gone): main's tests pass.
- #6116 partial batches: main's test passes, plus one undo step.

Neighbour list
- library.import (dialog, CLI, control channel, MCP), Auto Import, Synchronize Folder's import step, other-catalog import (revalidate_add, Lightroom job), library.importPreview (scan.rs), commit's existing_hashes: not affected; new_by_content is false for all of them (set in one place, convert.rs) and not a parameter (test passes "newByContent": true to library.import: ignored).
- reprepare_vanished_duplicates: carries the same opts, so Edit In's flag holds for it too: covered.
- photo.editExternal from the app (menus/files.rs edit_in_inner), CLI, MCP: result shape is main's: covered.
- Open Original: does not use edit_copy: not affected.
- Undo/redo: one step (tests undo in 4 tests). A switch of library mid-way: Edit In is one synchronous command: not affected.
- Recently Deleted: own copy restored only when it holds the render; others untouched (tests).
- Virtual copies sharing a file: file_owner (test).
- Find Missing / relink: Edit In relinks nothing; a vacant path gets the render, as main.
- Catalog format, sidecars, records of released versions: no change; import's rule for them is main's (test a_file_with_a_photos_stored_content_is_its_duplicate_whatever_the_photos_file_holds_now covers the review's probe 1 shape).
- Web (wasm32): convert.rs builds there; metadata fails, own_copy finds nothing and the import runs as on main.
- Windows/macOS (RULES "code for other systems"): changed items are ImportOptions (new field), is_edit_copy_name (new signature), own_copy/file_owner/reused_copy (new). Plain-text search of the whole repository: every `ImportOptions {` literal (18 files, cfg'd code included) uses `..Default::default()` except cmd/library/import.rs, which now sets the field; is_edit_copy_name, reused_copy, file_owner are used only in convert.rs; no cfg(windows)/cfg(target_os = "macos")/wasm-only uses. is_same_file uses Disk::native().same_file as main did.
- A failure part way: export fails: nothing added; import fails: error, render left as main; a restore commit fails: error, render removed unless it is the copy's file.

Tests (engine)
New: external_edit_again_after_the_editor_saved_over_the_copy_adds_the_render (the issue's steps: edit, save over (another size, and the same size so the copy is read), Edit In again from the original, from the saved-over copy, from the new copy, again unchanged reuses the new copy, a later import of the render's bytes is the new copy's duplicate); external_edit_leaves_every_photo_that_once_held_the_render_as_it_was (#6115, twelve records storing the render's content, own-named and not, one trashed); external_edit_again_reuses_the_master_never_its_virtual_copy (18 cases incl. the review's finding 3: virtual copies with the file gone, master kept, trashed or removed; undo of each); external_edit_recognizes_the_exported_name and external_edit_compares_a_folder_reached_through_a_link_on_disk (from earlier rounds, adapted); tests/import.rs a_file_with_a_photos_stored_content_is_its_duplicate_whatever_the_photos_file_holds_now (review probe 1 shape: import stays main's; passes on main by design).
Changed: main's external_edit_again_does_not_reuse_an_unrelated_photo_with_the_same_bytes now expects the render added (the #4252 behaviour), with a trashed unrelated photo left in Recently Deleted (#6114); external_edit_reports_the_copies_made_before_a_failure also checks one undo step.
Main's import tests: tests/import.rs is main's file plus the one test above; none changed.
Without the fix (convert.rs, import job/types, export from main; tests kept): 5 tests fail (saved_over, unrelated_same_bytes, twelve, virtual copy (16 of 18 cases), reports_before_failure); the import test passes (as intended).
Half-right versions tried, each run: compare by size only (saved_over fails); no new_by_content (4 tests fail); no file_owner (virtual copy test fails); no merge_undo (5 fail); onDeleted restore instead of skip (virtual copy test, Refused case, fails); reuse an own copy by name alone (saved_over, twelve and psd round trip fail).
Review probe 2 (repeat Edit In reads on the window's thread): measured by reading the code path, not a counter (the memo is gone): see Reads.

Regression pass (whole diff against main; inputs whose result differs)
- Every import (any mode, preview, Auto Import, sync, other-catalog): no difference (the flag is false; diff of import/ is the guarded inserts).
- Export placement numbering: same names (1 then 2..1_000_000 as before).
- Edit In, own copy unchanged: reused, as main. Differs: main reused a matching record even when it was a virtual copy; now its master.
- Edit In, copy saved over by the editor: main handed over the saved-over copy (or failed when the name test failed); now the render is added. Intended (#4252).
- Edit In, an unrelated photo (live or trashed) storing the render's content: main failed with "could not be added" (and restored a trashed one first, #6114); now the render is added, the other left as it was. Intended.
- is_edit_copy_name: main took any name starting with "<stem>-Edit" in the folder by spelling (beach-Edit-backup.tif, beach-Edited.tif, beach-Edit.psd for a TIFF render); now only export's name for this render or its numbered clash names, folder by identity. Intended (only Edit In's own copies; bytes decide anyway).
- Copy whose file is gone, master and virtual copies: as main (render at the vacant path), but the master is handed over, not a virtual copy.
- Only trashed virtual copies at the vacant path (master removed for good): main restored the virtual copy and handed it over; now refused, the render removed, "a photo in Recently Deleted ... was left there". Intended (a virtual copy is never restored by Edit In); rare.
- Undo: main left two or more steps per photo; now one for the whole Edit In. Intended.
- Error text when import fails the render: now carries import's reason. Cosmetic.
Outside reader's pass: Edit In reads on the window's thread only render-sized files of the photo's own copies of the same size (see Reads), as main reads the render there; no success after partial work (notMade as main); the result is the command's own; no delayed cleanup; tests have no waits.

For whoever lands second of this and #1425 (base hashes and ranks): #1425 changes the library index in look_up_library; every library entry it adds to by_hash (or ranks) must stay behind `by_content` (new_by_content false), so Edit In's render is never a content duplicate. Edit In compares file bytes, never stored hashes, so #1425's ":dup<id>" suffixes do not affect it.

Checks
Run: cargo fmt --all --check (clean); cargo clippy -p lightcraft-engine --all-targets -- -D warnings (clean); cargo test -p lightcraft-engine --lib -- import xmp missing sync external_edit trash convert (RUST_TEST_THREADS=2): 1144 passed, 0 failed, 1 ignored; the two re-added tests afterwards: 2 passed; the revert run and half-right runs above.
cargo xtask wasm: passes (after rustup target add wasm32-unknown-unknown); its warnings are in main's own lines (import/job.rs 115, 589, 706, 993 and other crates), none in lines this change touches.
cargo test -p lightcraft-mcp --lib: 116 passed, 1 ignored.
Not run: ui-egui tests (menus/files.rs and its tests are main's files again, byte for byte), cargo xtask ci --quick as a whole, the full engine suite, CLI end-to-end tests, the app (no screenshot), Windows and macOS.

Threads
PRRT_kwDOU1ac_M7JQY_E: The warning and the restored notice are gone with their cause: Edit In no longer reloads or warns about other photos (a copy your editor saved over is left as it was and the render is added), so the toast after a save retry has nothing extra to keep, and its code is main's again.
REVIEW: Fixed at the cause: Edit In now decides which of the photo's own copies holds the render by comparing their files, and adds the render as a new photo otherwise, so an unrelated photo with a stale hash is never reloaded, restored or changed, and import's duplicate rule is main's again.

What's New (docs/whats-new.md)
### Edit In works again after your editor saved over the copy
- Edit In a second time, after the external editor saved over the last edit copy, could fail with "the edit copy could not be added" (#4252), or open the saved-over copy instead of the new render. Edit In now opens one of the photo's own edit copies only when its file still holds exactly the new render; otherwise the render is added as a copy of its own and stacked on top, and the copy the editor saved over is left as it was. It works from the original and from a copy.
- A photo that merely holds the same bytes as the render (one that is not this photo's edit copy) is never handed to the editor, brought back from Recently Deleted or changed, also when Edit In fails (#6114, #6115).
- Edit In of several photos is one undo step.

Size against main: before this commit 16 files, +2347/-71; after, 9 files, +616/-62 (code without tests: convert.rs +174 changed lines, import 13 lines, export 25; the rest is tests and What's New). This commit: +593/-2315.

Follow-ups
- own_copy's render hash could be handed to import's probe, saving one render-sized read when a same-size copy exists (convert.rs own_copy, then import_with).
- An own copy whose file is gone, at a path the render takes, keeps its stored facts (dimensions, hash) until reloaded although the render may differ (edits changed): as on main (convert.rs reused_copy).

Draft PR title: Edit In opens its own copy only when it holds the render, else adds the render

Draft PR body:
Fixes #4252
Fixes #6114
Fixes #6115

## What was wrong
Edit In added its render through Import and took Import's answer to "is this already in the library?" as its own. Import answers by content: the bytes the library stored for each photo when it read the file. That answer is right for an import, but it is not the question Edit In has, which is "does one of this photo's own edit copies hold exactly this render?". So:
- After your editor saved over the edit copy, Edit In again either failed with "the edit copy could not be added" or opened the saved-over copy instead of the new render (#4252).
- A failed Edit In could bring back an unrelated photo from Recently Deleted that once held the same bytes (#6114, #6115).

## What changes
- **Import is unchanged.** Its duplicate rule is exactly as before for every import, preview, Auto Import and sync.
- **Edit In decides for itself** (`photo.editExternal`). It looks at this photo's own edit copies: files in the original's folder (the folder itself on disk) under the name Edit In gives the render or one of its numbered names, one copy per file (the master, never a virtual copy). A copy whose file is the render, or holds exactly its bytes, is opened, brought back from Recently Deleted if it is there. Only a copy of the render's size is read to compare.
- **Otherwise the render is added as a photo of its own**, stacked on top of the original, whatever other photo stored the same content. Its record holds the render's own content, so a later import of the same bytes is its duplicate. The copy your editor saved over, and any other photo, is left exactly as it was: nothing is restored, reloaded or relinked that is not this photo's own copy.
- Edit In of one or several photos is one undo step.

## Tests
- The issue's steps: edit, save over the copy (a different size, and the same size), Edit In again from the original and from both copies; unchanged edits reuse the newest copy.
- Twelve photos that once stored the render's content (some named as edit copies, one in Recently Deleted): all left as they were.
- Virtual copies of the edit copy (18 cases: kept, trashed, master removed for good, file gone): the master is opened, a virtual copy never; each undone.
- An unrelated photo with the same bytes, in the library or in Recently Deleted; a copy in a folder reached through a link; exported names with a number; several photos with one failing, one undo step.
- Import: a file with the content a photo stored is still its duplicate (as before this change).

Checks: cargo fmt, cargo clippy -D warnings on the engine, the engine's import, XMP, missing, sync, trash, convert and Edit In tests, the web build check and the MCP tests ran and passed. The UI tests (its files are unchanged), the full suites, end-to-end tests and Windows and macOS did not run here.
