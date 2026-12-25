Report: storytold/lightcraft#903, trimmed to the core

Branch: claude/903-r3, one commit
Head: f5a1bc21abe101d56a872b3cc095257f5d108778
Base: cc97511474b2742570d03a103ac6f4d0ab9737e9 (upstream/main, "Merge #6649 into main")
Made from claude/903-r2 at f32639591, rebased onto upstream/main (only docs/parity-checklist.md and docs/whats-new.md conflicted; both sides kept), then trimmed and squashed. Co-authored-by for @itrycodinganditsbad kept. No PR is open for #903.

Removed
- Drive-root detection: the saved thumbsDirDriveRoot flag, is_drive_root, folder_there, DiskCache's drive_root, their test and texts. A chosen folder counts as there when it is a folder.
- The registry of libraries sharing a folder: .lightcraft-libraries, the move/delete refusals, sharedWith and the "Also used by" hint, and its test.
- same_folder's probe file. Folders are now compared by Unix device + inode, else the resolved path (links, junctions, `..`, letter case). Nothing is written to compare them, and Settings no longer compares folders at all. What this leaves out: a second mount of the same network share at another path (its own device number) looks like a different folder. Choosing it with Move or Delete would remove the thumbnails in use as copies "already there"; only regenerable cache files are at stake. check_writable (shared with smart previews) still writes and removes a test file, but only when a folder is chosen.

Kept
- The per-library folder setting and library.thumbnailCacheLocation; absolute paths only; no fallback when the folder is missing; a chosen folder is never made again; Move / Leave / Delete; the same-folder and inside checks; move_one never deletes a file that is its own destination; the background job.

Findings fixed
- Tidy pass writing into a chosen folder: DiskCache::needs_tidying is false for a chosen cache (crates/preview/src/disk.rs), so the tidy never writes .lightcraft-thumbs or CACHEDIR.TAG into a folder that was there before it was chosen, or into one that is missing. The tag is still written once, by the command, into a folder it made for the cache.
- Choosing the same folder again: the early return is gone. The folder in use chosen again by any name now attaches a fresh cache (it counts its files again) and saves. If that chosen folder is missing, the answer is an error ("not available"), and the folder is not made.
- Closing wording: close_library does not retire the cache, so the docs and PR now say: opening another library stops the job; Quit asks first, as for other tasks that can be stopped.

Shared helper with claude/6896-smart-folder (8fd61a26b, on origin): it adds crates/preview/src/folder.rs with same_file, same_folder and within. This branch adds the same module, path and names, so the thumbnail and smart-preview commands use one helper. The bodies differ: this one has no probe. Whichever lands second will get an add/add conflict in folder.rs. Resolve it by keeping one copy, and decide then whether to keep the probe. Not merged.

Tests
- New: preview a_chosen_cache_folder_is_never_tidied. With the make_dir guard in needs_tidying reverted, it fails at tests.rs:258 (run and seen).
- New: engine a_missing_chosen_thumbnail_folder_is_not_measured_nor_made_again (no low-disk read of a missing chosen folder; choosing it again while missing is refused and makes nothing; once it is back it is the folder in use, same: true). With the missing-folder refusal disabled, it fails at import.rs:4070 (the command answered Ok, same: true, available: false) (run and seen).
- Kept from r2 and still passing: thumbnail_cache_folder_is_chosen_per_library, thumbnail_cache_folder_named_another_way_is_the_same_folder, thumbnail_cache_move_runs_in_the_background, and in preview disk_cache_makes_its_own_folder_but_never_a_chosen_one, disk_cache_files_move_and_go_alone, a_cache_folder_named_another_way_is_never_emptied, a_cache_move_stops_when_asked_and_caps_its_failures.
- Removed with the features they tested: a_chosen_drive_root_is_not_written_while_its_drive_is_away, a_chosen_drive_root_is_missing_while_its_drive_is_not_mounted (its disk-space part moved into the new engine test), a_thumbnail_cache_folder_two_libraries_chose_is_not_emptied_by_one.

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -D warnings --all-targets for lightcraft-preview and lightcraft-engine: clean. lightcraft-ui-egui --lib: clean.
- cargo test --lib, RUST_TEST_THREADS=2: lightcraft-preview 47 passed; lightcraft-engine 4077 passed, 12 ignored.
- cargo test -p lightcraft-ui-egui --lib filtered to settings_dialog (1), notices (9), clear_cache (7), a_saved_cache_size (1), performance (18): all passed.
- cargo xtask layers, assets, roots, parity: OK. cargo xtask wasm: OK. Its two warnings (preview pool.rs DROP_WAIT, engine face_download.rs unused import) are in files this branch does not touch.
Not run: full cargo xtask ci or ci --quick; the full ui-egui suite (it runs out of memory here); ui-egui clippy --all-targets; the Windows leg; macOS; a real unmounted drive, network share or second mount; the desktop app with a real folder picker; a headless snapshot of Settings.

Follow-ups (not changed here)
- library.smartPreviewsLocation deletes complete smart previews when the folder in use is chosen again through a link with Move (crates/engine/src/cmd/previews.rs smart_location, crates/engine/src/smart.rs migrate). claude/6896-smart-folder addresses it.
- crates/engine/src/library.rs open_stores: opening a library that is not on disk after one that is leaves the previous disk cache attached.
- Neither location command checks path against the automation write root.
- Settings polls the folder status every 2 s on the UI thread (two stats plus disk::any); a hanging share can stall a frame.

Draft PR
Title: Choose the thumbnail cache folder per library (#903)

Body:
Fixes #903

The thumbnail cache always lives in `<library>/thumbs`. When the library sits on a network share or a slow disk, the grid waits on that drive. Smart previews already have a folder setting per library; this adds one for the thumbnail cache.

This builds on #1002 by @itrycodinganditsbad (credited as co-author), redone on current main with their design: the command, `thumbsDir` in prefs.json, `DiskCache::chosen` and the Move / Leave / Delete choice.

What it does
- Settings > Performance > Preview cache gets a Folder row, Choose Folder… and Use Library Folder. While the folder in use holds thumbnails, it also asks Move, Leave or Delete. All of it goes through `library.thumbnailCacheLocation {path?, reset?, existing?, wait?}`, which also works from the command line, the control channel and MCP. The web build keeps thumbnails in the browser and has no such setting.
- The folder must be an absolute path that exists (or whose parent exists) and can be written, not inside a library's folder and not inside the folder in use. A folder made for the cache gets CACHEDIR.TAG; a folder that was already there gets no mark, also not from the cache's tidy pass.
- If the chosen folder is missing when the library opens, a notice says so, Settings shows it in red, and thumbnails stay in memory. Nothing is written to the library drive and the folder is not made again, also when it is chosen again while missing. The low-disk check skips it rather than measuring the drive above it.
- The folder in use chosen again under another name (a link, `..`, letter case, a bind mount) only changes the setting. Moving and deleting also refuse on their own to treat a folder, or a file, as its own destination.
- The new folder is used at once. Moving or deleting the old thumbnails runs in the background with a row in the activity stack that can stop it. Opening another library stops it too, and Quit asks first. What is not handled stays in the old folder. Another folder change is refused while it runs.
- Libraries may share a folder. Each keeps it within its own size limit, and moving, deleting or discarding thumbnails there (Discard Preview Cache included) affects all of them. Thumbnails are made again when needed.

Limits
- A mount point left behind by an unmounted drive looks like an ordinary empty folder, and thumbnails are written into it.
- Folders are compared by device and inode or by their resolved path, without writing anything. A second mount of the same network share at another path looks like another folder.

Tests: engine thumbnail_cache_folder_is_chosen_per_library, thumbnail_cache_folder_named_another_way_is_the_same_folder, thumbnail_cache_move_runs_in_the_background, a_missing_chosen_thumbnail_folder_is_not_measured_nor_made_again; preview disk_cache_makes_its_own_folder_but_never_a_chosen_one, disk_cache_files_move_and_go_alone, a_cache_folder_named_another_way_is_never_emptied, a_cache_move_stops_when_asked_and_caps_its_failures, a_chosen_cache_folder_is_never_tidied.

Checks: cargo fmt; clippy -D warnings for preview and engine (all targets) and ui-egui (lib); lib tests for preview and engine; ui-egui lib tests filtered to settings_dialog, notices, clear_cache, a_saved_cache_size and performance; xtask layers, assets, roots, parity and wasm. Not run: the full `cargo xtask ci`, the full ui-egui suite and the Windows leg (letter case and junctions there rely on `canonicalize`).

Not changed here: `library.smartPreviewsLocation` deletes smart previews when the folder in use is chosen again through a link with Move; that has its own issue (#6896).
