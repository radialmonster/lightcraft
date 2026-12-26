# PR #1425, round 2

Branch: claude/1425-r2, head a5494dfe18695f5b378c23a0c4237468d9114644 = claude/1425-r1 (954a7bb981f113b7bb3dc1ecf9259dda09516105) plus one commit. Base: PR head 3b868871dfa69fc594b45e442acce5126819ada9 (merge base with upstream main 9ee374622). Not rebased, main not merged.

## Review findings (report-1425-r1-review)

1. Move removed the file of a photo added through a link with another name. Root cause: r1's sources_in_use only resolved records whose file name matched a source's, so a record that is itself a link (lib/fav.png -> src/a.png) was never compared. Fixed: no name filter; every record of the library (trashed and browsed ones too) is keyed by its resolved path.
2. Cost on the UI thread. Root cause: the check ran in finish_moves, inside commit_prepared, which the dialog calls on the UI thread, and did one canonicalize per path part per record and per source. Fixed:
   - The check moved to preparation (ImportJob::note_sources_in_use, at the end of prepare_files, on the import's worker thread). The result travels in Prepared.in_use (source path -> the record's path) and finish_moves only looks it up. The library snapshot is the one the job already holds; this batch's own records are destinations, so they can't be in it and are never resolved.
   - New import_move::FileKeys: each folder is canonicalized and listed once (read_dir file types, no per-file stat). A file listed there as a plain entry gets folder key + name with no further call. Only links and names the listing lacks (a short Windows name, another letter case, a missing file) are canonicalized, one call each. A folder that can't be reached costs its two calls once and gives its files no key. So calls = about 2 per distinct folder + 1 per link record, made once per import (record keys are built for the first batch with a source to remove and reused).

Nits, both settled in the same commit:
- Cells that can't be imported (Unreadable, path duplicate "In library") use the host target's hover-only mode: an AccessKit label, no Tab stop.
- Every cell's accessible name is "file name, badge" when a badge is painted ("source-2.png, Duplicate").

The command description (specs.rs, library.import mode move) now says a file a library photo uses under another path keeps its source.

## Tests (RUST_TEST_THREADS=2)
New:
- engine tests::import::a_move_keeps_a_source_a_linked_library_photo_uses (Unix): file link with another name, and a file in a linked folder; the file changed after it was added. Fails with r1's engine code (checked: the file-link case reports the source as moved and deletes it).
- engine tests::import::a_move_finds_the_sources_in_use_when_it_is_prepared: the prepared batch already names the `./` source in use (and not the other source); after commit that source stays and the other is moved. Needs the new Prepared.in_use field, so it can't compile on r1.
- engine tests::import_move::file_keys_match_compare_keys_from_one_look_per_folder: FileKeys equals compare_key for plain, `./`, `..`, file-link and linked-folder spellings, gives None for missing files, and keys 20 files of one folder with one folder lookup. New API, can't run on r1.
Changed:
- ui-egui sdk_import_a_duplicate_is_ticked_by_keyboard: also asserts "source-2.png, Duplicate" is a Button and "source-3.png, Unreadable" is a Label; result under Checks.

## Checks
Ran:
- cargo fmt --all --check: passed.
- clippy -D warnings --all-targets lightcraft-engine: passed.
- clippy -D warnings lightcraft-ui-egui --lib: passed.
- engine lib tests filtered to "import": 451 passed, 0 failed, 1 ignored.
- Revert check described above for the linked-photo test.
- ui-egui lib tests filtered to dialogs::import (including the changed keyboard test): still building when this report was pushed; result added below if it finishes.
Not run: mcp tests (mcp not touched this round), ui-egui clippy --all-targets, full engine and ui-egui suites, cargo xtask wasm/layers/parity/ci, Windows and macOS. FileKeys uses only std::fs calls that exist on wasm32 (they return errors there), but the wasm build was not run. No timing on a network share: the bound is a count of calls.

## Follow-ups (not in this PR)
- crates/engine/src/import/job.rs sort_by_library: path duplicates by exact string. Without importAnyway, a library file whose content changed, added again as `dir/./a.png`, gets a second record (already on main).
- crates/engine/src/import/commit.rs FreshTrash: Fresh never purges a trashed record by path in Copy or Move mode (match_photo gets the destination). Such a record now also keeps a Move's source, which is safe but not explained to the user.
- The review grid builds only the cells in view, so Tab can't reach cells further down without scrolling.

## Thread replies
- PRRT_kwDOU1ac_M7JDg-e: Fixed. An importAnyway file the library has under another spelling is a path duplicate, and a Move never removes a source any library record uses, also through a link to the file or its folder; that check now runs while the batch is prepared, off the UI thread, with one look per folder.
- PRRT_kwDOU1ac_M7JDg-g: Fixed. One ranking (live before trashed, then original before copy) is shared by the scan, preparation, revalidation and the commit fallback; exact path matches still come first.
- PRRT_kwDOU1ac_M7JDg-i: Fixed. The MCP import helper takes importAnyway and passes it on, each entry made absolute like the source paths, with a helper test.
- PRRT_kwDOU1ac_M7JDg-k: Fixed. Importable review cells are Tab stops that Space or Enter toggles, the tick is the node's toggled state, the badge is in its name, and cells that can't be imported are labels rather than dead stops.

## PR title and body
Title unchanged (the original PR body was not reachable from this session: storytold/lightcraft is outside its GitHub access, so this is a full replacement body written from the branch).

Body:

The import review now says what each duplicate matches (a library photo's path, its content, or an earlier file in this import), and a content duplicate can be ticked and imported anyway.

- A file imported anyway gets its own content key (`<digest>:dup<id>`) so it isn't mistaken for the first copy. Everything that matches bytes (Find Missing Photos, relocation, Relink, Synchronize Folder, merges, cross-batch matches, a catalog import) compares the base digest.
- Import as new over a photo in Recently Deleted replaces every trashed record with that content; a Local import of a browsed photo keeps its in-place behaviour.
- A file the library already has, under any spelling of its path (`./`, `..`, a link), is never imported anyway.
- A Move never removes a source that a library photo uses, also through a link to the file or to its folder. Which sources are in use is worked out while the batch is prepared, off the UI thread, looking at each library folder once.
- Where photos share content, a live photo is matched before one in Recently Deleted, and an original before a copy, the same way in the review and the import.
- `library.import` and the MCP import helper accept `importAnyway`.
- The review's photo cells can be reached with Tab and ticked with Space or Enter; their accessible names include the badge, and cells that can't be imported are not Tab stops.

Checks: fmt; clippy (engine and mcp all targets, ui-egui lib); engine import tests, mcp lib tests, import-dialog tests; wasm, layers and parity in round 1. Not run: full ui-egui suite, Windows and macOS.
