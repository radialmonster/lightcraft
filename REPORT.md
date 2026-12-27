Branch: claude/5593-d9
Head: 296c8f1533205dd2fad2e15b9ddb92d7dfdf44eb
Base: claude/5593-d8 d7262dbb19611fb7bc4ac640cf0228f5396ca94d (one commit on top; pushed normally, no force-push).
Merge: none. d8 still merges into current upstream/main without conflict (git merge-tree), so per the brief no merge commit.

Task: findings 1 and 2 of claude/report-5593-d8-review, by the brief's DECISION (one list of possible copies, taken once, used for placement and for the byte match).

Root cause
Symptom (finding 1): Edit In after the edit copy's file was deleted outside the app handed the OLD copy's record to the editor for the new render (stale content hash, old dimensions, the copy's own -2 exposure on top of a render that already carries +1.5), restoring it from Recently Deleted when it was there. Second symptom: with only trashed virtual copies at the vacant name (master removed for good), Edit In was refused every time.
- Why was the old record handed over: own_copy matched a record whose path is the render (d8 convert.rs:726, is_same_file(path, out)), and import's by_path index (import/job.rs:1275, exact spelling) names that record too (main's path: duplicate, or restore by relink).
- Why did a record name the render: the render was written on the vacant name that record holds. Placement asked only the disk whether a name is free (d8 edit_copy passed Disk::native(), whose exists is symlink_metadata, export/place.rs:54).
- The decision in the code: a name was owned by two things (a file on disk, and the library records bound to it), and Edit In's placement listened to only one, then treated the other's binding (record path == render path) as identity. Stop: the next "why" (records are bound by path) is the catalog's design.
Other symptoms of the same cause: the trashed copy restored by relinking to a different file (main's #3628 test behaviour); #6158's spelling rule (a path match that needed spelling cases); d8 reused_copy's two "is the render the copy's own file" checks; d8's post-import fallback that reused a duplicate-by-path record; the virtual-copy refusal loop. With the placement rule none of these can happen, so all that code is removed rather than patched.
What the rounds had in common: each round added or dropped path-matching rules (held-path rule 92626def6, gone_copy_for, relinking, spelling) next to the byte match. This commit makes the wrong state impossible: one list (edit_copy_records) decides both where the render may go and which record may be opened; the render never lands on a held name, so no record can ever be matched by path, and bytes alone decide. Code removed: the path match in own_copy, the post-import duplicate fallback, is_same_file checks in reused_copy, is_edit_copy_name. Added: one HashSet of held names and a 5-line exists closure. Simpler design considered: keep the vacant-name reuse and Reload from Disk the record; rejected because it still matches by path, rewrites the user's record and keeps the refusal loop.
Main in the gone case: main wrote the render at the vacant name and import's by_path made the old record the "duplicate" (or restored a trashed one by relinking), so main handed over a record whose stored facts and develop settings describe another file (the review's probe: handed PhotoId(2), stored hash != file hash, exposure -2 kept). That hand-over was wrong because a path says where a record's file was, not what it holds. Now the old record stays exactly as it was (missing, or in Recently Deleted; Find Missing works on it) and the render is added beside it.
Finding 2 (cost): the folder identity was asked per library photo before the name test (d8 convert.rs:791). Now the name test (export's own names, folded for letter case, pure string) runs first; only the few records that pass and spell their folder differently ask the folder identity, once per spelling (memo).

What changed (296c8f153)
- cmd/convert.rs edit_copy: edit_copy_records(s, export_name, dir, same_dir) collects once, before the render, every record (live, trashed, virtual, file gone) whose file name is the export name or a numbered clash name (letter case folded as a disk may: fold_key, ASCII fast path) and whose folder is dir (spelling, else one identity question per distinct spelling), each with file_owner. Placement uses Disk { exists: file there OR folded name held by one of those records, publish_new durable, same_file native }. own_copy takes the same list and compares bytes only (size first, render hashed once). reused_copy always removes the render. If import leaves the render out (only an import failure can now), the render is removed and import's reason given.
- export.rs: fold_key re-export no longer cfg'd off for wasm (convert.rs uses it on every target; pure function).
- Tests and What's New (below).

A record outside the folder can't be hit: import's by_path matches the exact spelling; a record whose exact path is the render's has dir's spelling as parent (Path equality, no file system call) and an export name, so it is in the list and its name is held. Shown by external_edit_holds_the_names_of_records_in_the_originals_folder_only ("elsewhere": a gone beach-Edit.tif in another folder does not number the render, record untouched) and the existing link test (a record spelled edit/via/.. into another folder is left as it was).

Neighbour list
- Export for everyone else: Disk::native and Placer untouched by this commit; only Edit In passes its own exists. Not affected.
- Import (dialog, CLI, control, MCP, Auto Import, sync, other-catalog): untouched by this commit; new_by_content still set only by Edit In. Not affected.
- photo.editExternal from the app menu (menus/files.rs), CLI, MCP, control channel: one engine path. Covered.
- TIFF and PSD, 8/16 bit, demo photo with dir: same code; the export name includes the extension (a .psd record does not hold a .tif name, unit test). Covered.
- Recently Deleted: trashed records hold their names and are restored only when their file holds the render's bytes. Changed (intended).
- Virtual copies: file_owner unchanged; a virtual copy is never restored. Covered (18-case table).
- Find Missing / relink: the gone record stays missing. Changed (intended; was handed over).
- Undo: commit-count merge unchanged; the table test undoes every case. Covered.
- Failure part way: export fails: nothing; restore fails: render removed (the copy's file holds the same bytes), error; import fails: render removed, error with reason. Covered by code reading; reports_before_failure test passes.
- Caches, presets, copy/paste, sync settings: do not read these names. Not affected.
- Web (wasm32): builds; fs calls fail there, held names still apply. Checked (cargo check wasm32).
- Windows/macOS (RULES "code for other systems"): changed items are edit_copy, own_copy (signature), reused_copy, new edit_copy_records/fold_name, removed is_edit_copy_name, fold_key's re-export cfg. Plain-text search of the whole repository: all uses are in crates/engine/src/cmd/convert.rs (and fold_key also in cmd/library/specs.rs:133, unchanged); no cfg(windows)/cfg(target_os = "macos")/wasm-only code uses them. Path equality accepts both separators on Windows.

Tests (crates/engine)
New: external_edit_again_leaves_a_copy_whose_file_is_gone_as_it_was (the review's probe, in the library and in Recently Deleted: copy edited -2, its file deleted, original +1.5; handed photo is new, its stored hash equals its file's, old record byte-for-byte as it was; then two more Edit Ins with unchanged edits open the added photo: photo count and file count unchanged); external_edit_again_beside_only_a_trashed_virtual_copy_adds_the_render_every_time (twice in a row, no refusal, the second opens the first's photo); external_edit_holds_the_names_of_records_in_the_originals_folder_only (record elsewhere / letter-case variant beside the original); cmd::convert::tests::edit_copy_records_ask_the_disk_only_about_records_with_an_edit_copy_name (200 photos in another folder and lookalike names beside the original: 0 questions; two records in another spelling of a folder: 1 question; gone, trashed, virtual and folded records all listed).
Changed: external_edit_again_reuses_the_master_never_its_virtual_copy (the 8 file-gone cases now expect the render added, every family record unchanged, stored hash = file hash; Refused is gone); main's #3628 test renamed external_edit_again_after_the_copy_was_trashed_and_its_file_removed_adds_the_render (now also asserts the trashed record unchanged and the render on another name); #6158 test renamed external_edit_again_keeps_the_render_beside_a_trashed_copy_named_by_another_spelling (both spellings: record unchanged, render kept beside it).
Without the fix (d8's convert.rs, tests kept): 6 fail (the 3 new integration tests, the table, the two changed ones); the unit test does not exist there.
Half-right versions, each run, each fails at least one test: no held names (7 fail); held names compared by exact spelling (holds_the_names fails); only live records listed (6 fail); folder asked before the name (unit test fails); name test by exact spelling (unit test and holds_the_names fail); no memo per folder spelling (unit test fails).
Cost measured under strace (local probe, not committed): library of the original in folder A plus 200 photos with existing files in folder B, Edit In twice: 0 file system calls on B in either round (d8 made 200 statx on B; main makes none, its name test was a pure string). The few calls added in A: own_copy stats the render and each listed copy that has an owner, reads only a same-size copy and the render (round 2: beach-Edit.tif stat and read, the render stat and read); exists adds no call. On a folder without file ids the number of questions is the same (0 here; one per other spelling of the folder otherwise), each costing compare_files' stats instead of the identity's two.

Regression pass (this commit; inputs whose result differs from d8 and from main)
- Copy whose file is gone, in the library or trashed, master or virtual copies: main and d8 handed over (or restored) the old record; now the render is added beside it under the next free name and the record is untouched. Intended.
- Only trashed virtual copies at the vacant name: main restored the virtual copy; d8 refused every time; now added, then reused. Intended.
- A gone record in the original's folder under an Edit In name that is not this photo's copy (e.g. a hand-made beach-Edit.tif imported, then deleted): main put the render on that name and handed that record over; now the render is numbered. Intended (no name a record holds).
- A gone record whose name differs only in letter case: the render is numbered also on a case-sensitive disk. Conservative; harmless.
- Unchanged copy whose file is there, saved-over copy, unrelated same-bytes photo, link folder, numbered names, PSD: same as d8 (tests pass unchanged).
- Import failure text: "import left it out" when import gives no reason. Cosmetic.
- Export (every other caller): no difference; Placer and Disk::native are untouched. Ordinary cases just around the rule: beach-Edit-1.tif and beach-Edit.psd records do not hold the .tif name (unit test); a record exactly at dir/beach-Edit-2.tif holds it.
Outside reader's pass: no waits or sleeps in tests; no new state outliving the command (the list lives inside edit_copy); the window's thread does no per-library-photo file system work; nothing reports success after partial work.

Checks run (head 296c8f153, RUST_TEST_THREADS=2)
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: clean.
- cargo test -p lightcraft-engine --lib -- xmp import export missing trash convert undo: 1396 passed, 0 failed, 1 ignored.
- cargo test -p lightcraft-mcp --lib: 116 passed, 1 ignored.
- cargo check -p lightcraft-engine --target wasm32-unknown-unknown: builds, no warning in changed files.
- The revert run, the six half-right runs and the strace probe above.
Not run: cargo xtask ci as a whole, the full engine suite, ui-egui tests (crate unchanged), CLI end-to-end tests, the app, Windows and macOS builds.

Follow-ups
- own_copy's render hash could be handed to import's probe, saving one render-sized read when a same-size copy exists (convert.rs own_copy, then import_with). From d8, still open.
- cmd/library/specs.rs:133 and convert.rs fold_name are the same helper; could share one in export/place.rs.

Threads
PRRT_kwDOU1ac_M7JQY_E: The warning and the restored notice are gone with their cause: Edit In no longer reloads or warns about other photos (a copy your editor saved over, or one whose file was deleted, is left as it was and the render is added), so the toast after a save retry has nothing extra to keep, and its code is main's again.
REVIEW: Fixed at the cause: the render is never written on a name one of the photo's edit-copy records holds, so no record is ever taken for the render by its path; a copy whose file is gone is left as it was and the render is added beside it, and only records named as edit copies are looked at on disk.

What's New (docs/whats-new.md, wrapped near 118 characters)
### Edit In works again after your editor saved over the copy
- Edit In a second time, after the external editor saved over the last edit copy, could fail with "the edit copy
  could not be added" (#4252), or open the saved-over copy instead of the new render. Edit In now opens one of the
  photo's own edit copies only when its file still holds exactly the new render; otherwise the render is added as a
  copy of its own and stacked on top, and the copy the editor saved over is left as it was. It works from the
  original and from a copy.
- A photo that merely holds the same bytes as the render (one that is not this photo's edit copy) is never handed to
  the editor, brought back from Recently Deleted or changed, also when Edit In fails (#6114, #6115).
- An edit copy whose file was deleted outside LightCraft keeps its name: the new render is added beside it instead
  of taking over the old copy with its old edits and details, and the old copy stays as it was for Find Missing.
- Edit In of several photos is one undo step.

Draft PR title: Edit In opens its own copy only when it holds the render, else adds the render

Draft PR body:
Fixes #4252
Fixes #6114
Fixes #6115

## What was wrong
Edit In added its render through Import and took Import's answer to "is this already in the library?" as its own. Import answers by content (what the library stored for each photo when it read the file) and by path. Neither is the question Edit In has, which is "does one of this photo's own edit copies hold exactly this render?". So:
- After your editor saved over the edit copy, Edit In again either failed with "the edit copy could not be added" or opened the saved-over copy instead of the new render (#4252).
- A failed Edit In could bring back an unrelated photo from Recently Deleted that once held the same bytes (#6114, #6115).
- When the edit copy's file had been deleted outside the app, the new render was written on its free name and the old copy's record was handed to the editor (brought back from Recently Deleted if it was there), with the old copy's stored details and its own edits applied on top of a render that already has them.

## What changes
- **Import is unchanged.** Its duplicate rule is exactly as before for every import, preview, Auto Import and sync.
- **Edit In decides for itself** (`photo.editExternal`). Before rendering, it lists once the records that could be this photo's edit copies: photos whose file name is the one Edit In gives the render or one of its numbered names (letter case aside), in the original's folder (the folder itself on disk), in the library or in Recently Deleted, virtual copies too, whether their file is there or not. The name is tested first, on the text alone, so other photos cost no disk access.
- **The render never takes a name one of those records holds.** So no record is ever taken for the render because of its path: a copy whose file is gone is left exactly as it was (Find Missing still finds it) and the render is added beside it.
- **A copy whose file holds exactly the render's bytes is opened** (the photo whose file it is, never a virtual copy), brought back from Recently Deleted if it is there. Only a copy of the render's size is read.
- **Otherwise the render is added as a photo of its own**, stacked on top of the original, whatever other photo stored the same content. Its record holds the render's own content, so a later import of the same bytes is its duplicate, and Edit In again with unchanged edits opens it. Nothing is restored, reloaded or relinked that is not this photo's own copy.
- Edit In of one or several photos is one undo step.

## Tests
- The issue's steps: edit, save over the copy (a different size, and the same size), Edit In again from the original and from both copies; unchanged edits reuse the newest copy.
- A copy edited in the library whose file was deleted, in the library and in Recently Deleted, with the original's edits changed: the render is added with its own content, the old copy is untouched, and two more Edit Ins open the added photo without adding anything.
- Twelve photos that once stored the render's content (some named as edit copies, one in Recently Deleted): all left as they were.
- Virtual copies of the edit copy (18 cases: kept, trashed, master removed for good, file gone): the master is opened, a virtual copy never; each undone. Only a trashed virtual copy left: the render is added, twice in a row.
- A gone copy in another folder, or named in another letter case; a copy in a folder reached through a link; exported names with a number; several photos with one failing.
- Disk access: 200 photos in another folder are never looked at on disk.
- Import: a file with the content a photo stored is still its duplicate (as before this change).

Checks: cargo fmt, cargo clippy -D warnings on the engine, the engine's XMP, import, export, missing, trash, convert and undo tests, the MCP tests and the web build check ran and passed. The UI tests (its files are unchanged), the full suites, end-to-end tests and Windows and macOS did not run here.
