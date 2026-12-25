Review of claude/903-r4 (8ed6ddc23, on upstream main d6ba08215), Fixes #903, against r3 (f5a1bc21a)

Verdict: CLEAN

What changed since r3: a Place (Library or Chosen) now goes with every listing, read, prune, move and delete, so `<hex>.jpg` counts as the cache's only in the library's own `thumbs`; chosen caches never read old names or tidy; Use Library Folder skips the "inside the folder in use" refusal; a relative hand-edited thumbsDir counts as not there (thumbs_there); same_folder became preview::folder::same_file/resolved.

Questions weighed:
- Files that are not the cache's in a chosen folder: scan_until, any, stats, move_all, remove_all and prune all go through is_cache_file_in(Chosen), which takes only `.lcthumb` and `.tmp<alnum>` of the cache's 32-hex shape inside shard folders, and never a link. A person's `<hex>.jpg` is not counted, moved or deleted (preview test and engine test cover it).
- Old .jpg in the library's own folder: Place::Library keeps main's behaviour: get/dims read OLD_EXT, needs_tidying/take_over_old/holds_only_the_cache are unchanged for make_dir = true, and move_all/remove_all from a Library place include .jpg (moved renamed to .lcthumb).
- Use Library Folder: from a chosen folder that holds the library, from the library folder hand-edited into prefs.json, from a relative path, and from a missing chosen folder (current_there false, held false, Leave) it switches; covered by the new engine test except the missing-folder case, which reads right.
- Setting change during a background move: refused while running; the job keeps its own `place` and `from`; opening another library drops thumbs_job and retires the cache (generation u64::MAX stops the move).

Findings: none.

Nits:
- crates/engine/src/library.rs:1323: a thumbsDir hand-edited to exactly `<library>/thumbs` is kept as a chosen folder (Place::Chosen), so its old .jpg thumbnails are neither read nor tidied until Use Library Folder is pressed and the library reopened (the "same folder" branch in previews.rs re-attaches but does not tidy). Nothing is lost; normalising a thumbsDir that same_file's the default to None at open would close it.

Draft PR text: matches the diff (test names, Use Library Folder always works, only current names count in a chosen folder, limits).

Hygiene: no CRLF, no scratch files, no other vendors' names in new prose; co-author credit present.

Checks run: cargo fmt --check (ok); clippy -D warnings for preview and engine --all-targets and ui-egui --lib (ok); preview lib tests 48 passed; engine lib tests at RUST_TEST_THREADS=2 filtered thumb 50, preview 405, library 255 passed, 0 failed.
Revert checks: preview a_file_named_like_an_old_thumbnail_in_a_chosen_folder_is_never_the_caches fails with the Place filter removed (OLD_EXT always the cache's, chosen dims reading old names); engine use_library_folder_works_from_a_folder_that_holds_the_library fails with the `custom.is_some()` guard on the inside-the-folder-in-use check removed.
Not run: full cargo xtask ci, wasm check, ui-egui tests, Windows/macOS legs.
