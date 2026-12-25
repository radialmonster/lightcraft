Report: storytold/lightcraft#903, choose the thumbnail cache folder per library

Branch: claude/903-thumbs-folder
Head: b060258aa2a207af2e11fe46fcb202d3b867d151 (one commit)
Base: 376b661762951def5a56f2d4f2ea14822c83e4d0 (upstream/main, "Merge pull request #6800")
Builds on: #1002 (5d2e67542) by Fabio Lussi. Credited with a Co-authored-by line on every commit (name and email from their commits). Their commit could not be cherry-picked: main moved about 10,000 commits, and the settings panel, tests and preview cache it touched were split up or rewritten. So this is a fresh change on main that reuses their design: the command name and shape, prefs.json `thumbsDir`, `DiskCache::chosen`, and the Move / Leave / Delete choice.

Recheck: no other open PR covers #903. A search for thumbnail cache folder finds only #1002 (closed). Main still always uses `<library>/thumbs` (crates/engine/src/library.rs, open_stores and set_cache_mb). #4919 and #4914 are open but touch cache size and cleanup, not the folder.

Root cause
The cache folder was fixed: every place that attaches the disk cache or reads its drive (open_stores, set_cache_mb, disk_space::check_disk_space) used `Library::thumbs_dir()`. A second problem sits underneath. `DiskCache::put` used `create_dir_all`, so a cache folder on a drive that went away would have been made again at the drive's mount point, on the system drive. That is harmless for the library's own folder, because the library's folder gate already stops writes. It is not harmless for a folder outside the library.

What changed
- preview: `DiskCache::chosen(dir, budget)` makes a cache that never makes its folder or anything above it. While the folder is missing, nothing is written and reads miss. The library's own cache behaves as before (it makes its folder and tags it). New `disk::move_all`, `disk::remove_all` and `disk::stats` touch only the cache's own file shapes. Old `.jpg` names move under the current name. A copy across drives goes through a temp file of the cache's own shape. `disk::tag` writes CACHEDIR.TAG. `PreviewCache::with_disk_cache`.
- engine: new command `library.thumbnailCacheLocation {path?, reset?, existing?: move|leave|discard}`, modelled on `library.smartPreviewsLocation`. With no arguments it returns {path, default, custom, available, bytes}. It refuses a relative path. It refuses a folder that is missing and whose parent is missing ("not available": no silent fallback, and nothing is made). It refuses a folder that can't be written (same `smart::check_writable`), and a LightCraft library's own folder, this one's or another's (the "other library" case). If thumbnails are cached, it asks for an explicit `existing` choice. A folder it makes gets CACHEDIR.TAG, so backup tools skip it.
- Change order, for renders running during a change: the new cache is attached first. That retires the old one, which waits for in-flight writes under the generation lock and refuses later ones. Only then are files moved or deleted, so nothing lands in the old folder afterwards. After Leave or Delete (or a Move with failures), what the background preparation thinks it has prepared is forgotten, so it renders again into the new folder.
- Library open and switching: `thumbsDir` lives in prefs.json, so each library has its own folder, and it is read again on every open. A chosen folder that is missing at open gives a library warning (new `LibraryWarningKind::ThumbnailFolder`, shown under "Thumbnail cache folder not available"). The cache stays attached to that folder through `DiskCache::chosen`: thumbnails stay in memory until the folder is back, with no fallback to the library drive. A relative path written into prefs.json by hand is reported and not used (memory only). A chosen folder has no library folder gate: it is not the library's folder, and a library on a network share that drops should not stop a local cache. The cache size setting and the low-disk check now use the folder in use.
- ui-egui: Settings > Performance > Preview cache gets a Folder row (shown in the error colour when unavailable, with a hint), Existing thumbnails (Move / Leave / Delete) and Choose Folder… / Use Library Folder. They are built like the smart-previews rows and registered for automation. The smart previews hint loses "The thumbnail cache stays in the library." The new strings are English only (rule 16, and the review point on #1002). No locale files were touched.
- docs: parity-checklist LR-PREF-LOCALSTORAGE and LR-CLOUD-SMARTPREVIEW rows plus a revision row, a What's New entry, faces.md, and the library.rs module comment.
- Command line and automation: the command is a normal engine command, so it works through `lightcraft-cli run`, the control channel and MCP. Web: the command and the UI rows are left out on wasm, as for smart previews. The web build keeps thumbnails in the browser store. What's New says so.
- Network and FAT/exFAT: the choice must pass a real test write (`check_writable`), which covers read-only and full volumes and shares that are not mounted. Cache names are lowercase hex with no characters FAT rejects. There are at most 256 shard folders. A move across volumes copies and then deletes. Nothing depends on links or exact timestamps.

Review points on #1002
- Locale edits must go to craft-i18n: done, English only here.
- Conflicts with main and no CI: this is fresh work on current main. CI has not run, because no PR is open.
- "The logic looks sound": kept. Changes from #1002: the cache in use is retired before files move (#1002 moved first, so a render running at that moment could write into the old folder). The library's own cache keeps main's folder making (#1002 changed it for every cache, which broke the existing test a_folder_the_cache_makes_is_tagged_as_a_cache_and_one_that_was_there_is_not). Library folders are refused. CACHEDIR.TAG is written for a folder made for the cache. The background preparation state is forgotten after Leave or Delete. The low-disk check follows the folder. `count` was dropped from the status reply: it listed the whole cache every 2 s while Settings was open. `bytes` comes from the cache's running total.

Tests
- preview `disk_cache_makes_its_own_folder_but_never_a_chosen_one`. It fails without the fix (a chosen cache allowed to make its folder, i.e. the old create_dir_all path): panicked at tests.rs:173.
- preview `disk_cache_files_move_and_go_alone`: move and delete take only the cache's files. Old `.jpg` names move under the new name, and another file in the folder stays.
- engine `thumbnail_cache_folder_is_chosen_per_library` (+ helper `thumbnail_cache_refusals`) covers: the default; refusal of a relative path, a missing drive (nothing made), this library's folder and another library's folder; the required `existing` choice; Move; a render holding the old cache writes nothing into the old folder after the change; CACHEDIR.TAG on a made folder; switching to another library and back; Leave; a chosen folder gone at open (warning, `available: false`, no write, not made again, nothing in the library's folder); reset. Without the `DiskCache::chosen` fix it fails at the "not made again" check (import.rs:3898). Without the command it does not compile.

Checks run
- cargo fmt --all --check: clean.
- cargo clippy -D warnings --all-targets for lightcraft-preview and lightcraft-engine: clean. For lightcraft-ui-egui, `--lib` is clean. `--all-targets` fails on main as well, with this toolchain (rustc 1.98.1): clippy reports `drop` of a closure in untouched test files (point_color_controls_tests.rs:271, history_sdk_action_tests.rs:375, date_picker/interaction_tests.rs:524, icon_button_tests.rs:191/212 and others). That is not from this change.
- cargo test --lib: lightcraft-engine 4047 passed, 12 ignored (RUST_TEST_THREADS=2). This ran before the final preview change, which only puts back main's behaviour for the library's own cache. After that change: lightcraft-preview 44 passed; engine filtered run (thumbnail, smart_previews_folder, disk_space, cache_mb) 61 passed.
- cargo xtask layers, parity, assets, roots: OK.
- cargo xtask wasm: OK (after adding the wasm32 target here). The one new wasm dead-code warning it showed is fixed.
- cargo test -p lightcraft-ui-egui --lib with filters settings_dialog, clear_cache, notices, a_saved_cache_size: 18 passed. The full ui-egui suite was not run.
- Headless snapshot (lightcraft-cli snapshot --library, with a chosen folder): Settings > Performance > Preview cache shows the Folder row with the chosen path, Use Library Folder, and the hint. Choose Folder… is hidden headless because there is no folder picker, as for smart previews.
Not run: the full `cargo xtask ci` / `ci --quick` (too heavy here: ui-egui's full suite runs out of memory). The Windows leg. The desktop window: I did not use a real folder picker, network share or unplugged drive. The tests use temp folders for those.

Follow-ups (not fixed here)
- crates/engine/src/library.rs:1392 (open_stores): opening a library that is not on disk (demo or in-memory) after one on disk leaves the previous library's disk cache attached, because there is no `else` that detaches it. Thumbnails of the in-memory library are then written into the other library's cache folder.
- crates/engine/src/disk_space.rs:62 `read`: for a folder that doesn't exist, it measures the parent instead. For a chosen folder on an unplugged drive, that is the mount point on the system drive, so the low-disk notice can describe the wrong drive.
- Automation roots (rule 18): neither `library.smartPreviewsLocation` nor this command checks `path` against automation read and write roots. The MCP server here does not enforce them for path parameters in general.
- Trailers: FIX.md names "Claude Opus 5.6" and another session's link. The commit uses this session's model and session link, so the trailer is accurate.
- Backups: on the desktop, the library is backed up as a folder (file.backupLibrary says so), and a chosen cache folder outside it is not part of it. A library restored elsewhere whose prefs.json names a folder that isn't there gets the missing-folder notice and keeps thumbnails in memory until another folder is chosen. The web build's backup keeps the browser store's thumbs as before.

Draft PR
Title: Choose the thumbnail cache folder per library, like smart previews (#903)

Body:
Fixes #903

The thumbnail cache always lived in `<library>/thumbs`. When the library is on a network share or a slow disk, the grid waits on that drive and the cache takes space there. Smart previews already have a folder setting per library. The thumbnail cache now has one too, with the same rules.

This builds on #1002 by @itrycodinganditsbad (credited as co-author), redone on current main.

What it does
- Settings > Performance > Preview cache has a Folder row, an Existing thumbnails choice (Move / Leave / Delete), and Choose Folder… / Use Library Folder. They call the new command `library.thumbnailCacheLocation {path?, reset?, existing?}`, which also works from the command line, the control channel and MCP. The setting is saved per library in prefs.json (`thumbsDir`). The web build keeps thumbnails in the browser and has no such setting.
- The folder must be an absolute path that exists (or whose parent exists), accepts a test write, and is not a LightCraft library's own folder. A missing drive is an error, never a fallback to the library drive.
- If thumbnails are cached, you choose to move, leave or delete them. The cache in use is retired before anything moves, so a render that is running can't write into the old folder afterwards. A folder made for the cache gets CACHEDIR.TAG, so backup tools skip it.
- If the chosen folder is missing when the library opens, a notice says so, Settings shows it in red, and thumbnails stay in memory. Nothing is written to the library drive, and the folder is not made again. For that, `DiskCache::chosen` never makes its folder. The library's own cache makes its folder as before.
- The cache size setting and the low-disk check use the folder in use.
- The new strings are English only. The smart previews hint drops "The thumbnail cache stays in the library."

Tests
- `thumbnail_cache_folder_is_chosen_per_library` (engine) covers the refusals, move, leave, reset, switching libraries, a render running during the change, and a chosen folder that is missing at open. It fails without `DiskCache::chosen` (the missing folder is made again).
- `disk_cache_makes_its_own_folder_but_never_a_chosen_one` and `disk_cache_files_move_and_go_alone` (preview).

Checks: fmt; clippy -D warnings for preview and engine (all targets) and ui-egui (lib); lib tests for preview and engine; xtask layers, parity, assets, roots and wasm. Not run: the full `cargo xtask ci` and the Windows leg. I did not try the Settings rows in a running app with a real folder picker, network share or unplugged drive. The tests use temp folders. ui-egui clippy with --all-targets fails on main with rustc 1.98 (`drop` of closures in existing tests). That is unrelated.
