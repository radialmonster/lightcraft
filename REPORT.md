Report: storytold/lightcraft#903, review fixes

Branch: claude/903-r4, one commit
Head: 8ed6ddc2336d10c26cfb713eeee1b8f2beb089b1
Base: d6ba0821586b532c9197f28137a756d437dc9597 (upstream/main, "Merge pull request #6859")
Made from claude/903-r3 (f5a1bc21a), rebased onto upstream/main without conflicts, then amended. The Co-authored-by line for @itrycodinganditsbad is kept. No PR is open for #903.

What changed against f5a1bc21a, apart from the rebase
1. Old cache name only in the library's own folder (finding 1)
   - crates/preview/src/disk.rs: new pub enum disk::Place { Library, Chosen }. New is_cache_file_in(place, shard, name): in a Chosen folder only <32 hex>.lcthumb and the cache's own <32 hex>.tmp* files are the cache's; the old <32 hex>.jpg name counts only for Place::Library. is_cache_file keeps its old meaning (Library).
   - DiskCache: scan_until (used by prune, clear, size) uses the cache's own place (DiskCache::chosen = Chosen); read() and dims() no longer fall back to the .jpg name in a chosen cache.
   - stats, any, move_all and remove_all take a Place argument; one is_thumbnail helper replaces two copies of the extension test.
   - crates/engine/src/cmd/previews.rs: thumbs_place(s) gives Chosen when thumbsDir is set, else Library; used for any() in the status and the held check, and stored in ThumbsJob (new field place) for the background move/delete.
2. Use Library Folder always works (finding 2)
   - previews.rs thumbs_location: the "inside the folder in use" check now applies only to a chosen folder (custom.is_some()), never to the library's own thumbs. So reset works after choosing a folder that holds the library, and from a hand-edited thumbsDir (the library folder itself, or a folder holding it).
   - No new refusal for choosing a folder that holds a library. It is harmless: only two-hex shard folders of the chosen folder are listed, one level deep, so <library>/thumbs is never listed as part of it, and with point 1 only .lcthumb and temp files there count as the cache's.
3. Nits
   - crates/ui-egui/src/dialogs/settings/performance.rs: a stopped job with total 0 shows "The thumbnails were left in {folder}." (no count); otherwise the count as before.
   - New previews.rs thumbs_there(dir) = absolute and a folder. Used for current_there in thumbs_location and in disk_space.rs (low-disk check), so a relative thumbsDir counts as not there everywhere (status already did, through thumbs_unavailable). Not gated to native, because disk_space uses it on wasm too.
   - crates/preview/src/folder.rs: same_folder removed (callers use same_file); resolved is now pub and inside_a_library uses it instead of its own copy.
   - Repeated text dropped: docs/faces.md is back to main's text; the LR-CLOUD-SMARTPREVIEW note is gone (its old sentence "The thumbnail cache stays in the library", now wrong, is removed rather than replaced); the parity changelog row is reworded to match; docs/whats-new.md is cut from four bullets to three shorter ones.
   - Commit message updated for the above; the Claude-Session trailer is this session's.

Tests
- New preview a_file_named_like_an_old_thumbnail_in_a_chosen_folder_is_never_the_caches: a <shard>/<32 hex>.jpg file in a chosen folder survives any, stats, get, prune, clear, move_all and remove_all; the library's own folder still reads it. With is_cache_file_in accepting .jpg in Chosen folders, it fails at tests.rs:267 (run and seen).
- New engine use_library_folder_works_from_a_folder_that_holds_the_library: choose the folder holding the library (move); a folder inside it is still refused; reset moves the thumbnail back and leaves the person's .jpg file untouched; then thumbsDir hand-edited to the library folder, reset works; then a relative thumbsDir is available: false, thumbnails: false, and reset works. With point 1 reverted it fails at import.rs:4106 (handled 2: the person's file was moved); with the custom.is_some() guard removed it fails at import.rs:4105 ("... Lib/thumbs is inside the thumbnail cache folder in use") (both run and seen).
- Existing preview and engine thumbnail tests updated for the Place argument; all pass.

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -D warnings: lightcraft-preview and lightcraft-engine --all-targets, lightcraft-ui-egui --lib: clean (engine rerun after the wasm fix).
- cargo test --lib, RUST_TEST_THREADS=2: lightcraft-preview 48 passed; lightcraft-engine 4116 passed, 12 ignored.
- cargo test -p lightcraft-ui-egui --lib filtered to settings_dialog (1), notices (9), clear_cache (7), performance (18): all passed.
- cargo xtask layers, assets, roots, parity: OK.
- cargo xtask wasm: the first run failed (thumbs_there named Path, not imported on wasm); fixed to std::path::Path, rerun OK. Its remaining warnings (preview pool.rs, engine face_download.rs, devices.rs, disk_space.rs SHOW_ROW_AFTER, import/job.rs, ui-egui) are the same without this round's changes.
- Engine and preview lib tests ran before the one-line wasm fix (a path spelling in a function signature); clippy and fmt ran after it.
Not run: full cargo xtask ci or ci --quick; the full ui-egui suite; ui-egui clippy --all-targets; the Windows leg; macOS; a real unmounted drive or network share; the desktop app with a folder picker.

Follow-ups (unchanged)
- library.smartPreviewsLocation with the folder in use named another way and Move (#6896, claude/6896-smart-folder; folder.rs will need merging, and that branch still has same_folder).
- crates/engine/src/library.rs open_stores: opening a library not on disk after one that is leaves the previous disk cache attached.
- Neither location command checks path against the automation write root.
- Settings polls the folder status every 2 s on the UI thread (disk::any); a hanging share can stall a frame.
- "(library default)" is not passed through tr (copied from the smart previews row).

Draft PR
Title: Choose the thumbnail cache folder per library (#903)

Body:
Fixes #903

The thumbnail cache always lives in `<library>/thumbs`, so a library on a network share or a slow disk makes the grid wait on that drive. Smart previews already have a folder setting per library; this adds one for the thumbnail cache. It builds on #1002 by @itrycodinganditsbad (credited as co-author), redone on current main with their design.

What it does
- Settings > Performance > Preview cache gets a Folder row, Choose Folder… and Use Library Folder, and asks Move, Leave or Delete while the folder in use holds thumbnails. It all goes through `library.thumbnailCacheLocation {path?, reset?, existing?, wait?}`, also from the command line, the control channel and MCP. The web build keeps thumbnails in the browser.
- A chosen folder must be an absolute path that exists (or whose parent does) and can be written, not inside a library's folder and not inside the folder in use. Use Library Folder always works. A folder made for the cache gets CACHEDIR.TAG; a folder that was already there gets no mark.
- In a chosen folder only files the cache writes now (`.lcthumb` and its temp files) count as thumbnails, so discarding, pruning, moving or deleting never touches a file of the person's that merely looks like an old thumbnail.
- If the chosen folder is missing when the library opens, a notice says so, Settings shows it in red and thumbnails stay in memory. Nothing is written to the library drive and the folder is not made again.
- The folder in use chosen again under another name (a link, `..`, letter case, a bind mount) only changes the setting.
- The new folder is used at once. Moving or deleting the old thumbnails runs in the background with an activity row that can stop it; opening another library stops it and Quit asks first. What is not handled stays in the old folder.
- Libraries may share a folder; each keeps it within its own size limit, and discarding there affects all of them.

Limits: a mount point left by an unmounted drive looks like an empty folder and is used. Folders are compared by device and inode or resolved path, so a second mount of one network share at another path looks like another folder.

Tests: engine thumbnail_cache_folder_is_chosen_per_library, thumbnail_cache_folder_named_another_way_is_the_same_folder, thumbnail_cache_move_runs_in_the_background, a_missing_chosen_thumbnail_folder_is_not_measured_nor_made_again, use_library_folder_works_from_a_folder_that_holds_the_library; preview disk_cache_makes_its_own_folder_but_never_a_chosen_one, disk_cache_files_move_and_go_alone, a_cache_folder_named_another_way_is_never_emptied, a_cache_move_stops_when_asked_and_caps_its_failures, a_chosen_cache_folder_is_never_tidied, a_file_named_like_an_old_thumbnail_in_a_chosen_folder_is_never_the_caches.

Checks: cargo fmt; clippy -D warnings for preview and engine (all targets) and ui-egui (lib); lib tests for preview and engine; ui-egui lib tests filtered to settings_dialog, notices, clear_cache and performance; xtask layers, assets, roots, parity and wasm. Not run: the full `cargo xtask ci`, the full ui-egui suite and the Windows leg.

Not changed here: `library.smartPreviewsLocation` with the folder in use named another way and Move (#6896).
