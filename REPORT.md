Report: storytold/lightcraft#903, round 2 (settling the review of claude/903-thumbs-folder)

Branch: claude/903-r2 (fast-forward of claude/903-thumbs-folder)
Head: f326395913a88f1f159908a5b614b6730411a43c (two commits: b060258aa from round 1, then this round's commit)
Base: b060258aa2a207af2e11fe46fcb202d3b867d151, which sits on upstream/main 376b66176 (#6800). upstream/main is now 22af65b40; not merged in (no conflict was looked for, none was needed for the checks).
Builds on: #1002 by @itrycodinganditsbad (Co-authored-by kept on this commit too).

Recheck: no PR is open for #903; nothing on main since 376b66176 touches the thumbnail cache folder.

All three review findings were real. Each is fixed at its root, with a test that fails when the fix is reverted.

1. The folder in use named another way
Root cause: "same folder" was a plain path compare (cmd/previews.rs, `new_dir == current`), and `disk::move_all` deleted the source whenever "the destination file is already there", which is true when the destination is the source itself. Deeper: neither `move_all` nor `remove_all` checked their own folders, so any caller that got the check wrong emptied the cache.
Fix:
- preview `disk::same_folder(a, b)`: identity (Unix device + inode, which also sees through bind mounts), else the resolved path (links, junctions, `..`, letter case), else a probe file written in `a` that turns up in `b` (a second mount of the same share). `disk::within` checks "inside" by identity, without probe files.
- `move_all(from, to)` does nothing when the folders are one; per file, a destination that is the source itself (same node) is never deleted. `remove_all(from, in_use)` does nothing when `from` is the folder in use. This holds whatever the caller checked.
- The command: the folder in use under another name only updates the saved setting (`same: true`, `handled: 0`); the library's own `thumbs` under another name is the default. Refused: a folder inside any LightCraft library (this one's or another's, any depth, e.g. `Originals`, `Smart Previews`, another library's `thumbs`), and a folder inside the folder in use.

2. A drive root whose drive is not mounted
Root cause: availability was `dir.is_dir()`. An unmounted drive's mount point is still a directory, on the system drive.
Fix: when a folder is chosen, LightCraft records in prefs.json (`thumbsDirDriveRoot`) whether it is the root of a drive of its own (Unix: a different device from its parent folder). While that is recorded, the folder counts as there only while it is still on a different device than its parent (`disk::folder_there`). That check runs at open (the library warning), in Settings (`available`), on every write (`DiskCache::chosen(.., drive_root)` in make_shard), and before the low-disk read. A folder that someone emptied on purpose is still on its drive, so it gives no false alarm. On Windows a drive that goes away takes `E:\` with it, so `is_dir` is enough there. A folder mounted into an NTFS folder is not detected (no stable device id in std).
Also fixed: `disk_space` measured the parent of a missing folder. `check_disk_space` now skips a chosen folder that is not there, so no wrong drive is described. `read` itself keeps the parent fallback, which is right for the library's own `thumbs` before it is made.

3. Move and delete on the interactive thread
Fix: the command switches folders first: it attaches the new cache, retiring the old one, and saves. Then it starts a `ThumbsJob` on its own thread, with an activity-stack row (kind `thumbnailFolder`, "Moving thumbnails" / "Deleting thumbnails", `Cancel::Flag`, progress per file). The command no longer lists the folder: `disk::any` stops at the first thumbnail. Failures are capped at 20 by name (`MAX_FAILURES`) plus a count. Decisions:
- The row's ✕ (or activity.cancel) stops it. What is not handled stays in the old folder. Nothing is lost: each file is renamed, or copied through a temp file and then removed.
- Library switch or close stops it, because the job watches its cache's retirement, the same way the cache tidy job does. The rest stays in the old folder.
- Quit: the row can be cancelled, so Quit asks first, as for other jobs. A kill mid-file leaves at most a `.tmpmove` of the cache's own shape, or a thumbnail in both folders.
- A second folder change while it runs is refused, and the Settings buttons are disabled.
- A drive that goes away mid-way: after a failure, if either folder is gone, the job ends with `stopped: "<folder> is not available any more"`. It does not fail file by file.
- At the end, a Move that did not move everything makes the background preparation forget what it prepared (`Session::settle_thumbs_job`, called from `start_waiting` after every command and every frame). Leave and Delete do so at once. The new cache recounts its size after files moved in.
- `wait: true` runs the job before answering, for scripts and the command line. Status: `job {action, from, taskId, running, done, total, handled, failedCount, failed, stopped}`.

Nits settled
- Another library's `thumbs`, or any folder inside a library: refused (above).
- The hidden Move/Leave/Delete choice: Settings shows it only while the folder holds thumbnails (`thumbnails` from `disk::any`), and sends `existing` only then.
- The size read: status gives `bytes` only when the cache has already counted it (`known_size`, else null). The folder is no longer listed when Settings opens.
- Two libraries sharing one folder: the chosen folder keeps a list of the libraries that chose it (`.lightcraft-libraries`, at most 64 entries, read capped at 64 KB; the tidy counts it as the cache's own). A library counts as another user only if it is still a library and its prefs.json still names that folder. Move and Delete away from a shared folder are refused and name the other library; Leave works. Settings names the other libraries and says that each keeps the folder within its own size limit, and that Discard Preview Cache empties it for all of them. The What's New entry says the same.

Not changed (nit): the status still stats the chosen folder (now two stats, plus `any`) every 2 s while Settings is open. On a share that hangs, that can stall a frame. The smart-previews row does the same.

Tests (all pass; each fails with its fix reverted, run and seen)
- preview `a_cache_folder_named_another_way_is_never_emptied` (Unix; a link and a `..` spelling; also a linked shard): with move_all's same-folder guard off, it fails at tests.rs:230 (2 thumbnails reported moved, i.e. deleted).
- preview `a_chosen_drive_root_is_not_written_while_its_drive_is_away`: with `folder_there` ignoring drive_root, it fails at tests.rs:260.
- preview `a_cache_move_stops_when_asked_and_caps_its_failures`: stop leaves the rest; failures capped with the full count.
- engine `thumbnail_cache_folder_named_another_way_is_the_same_folder` (Unix; links to the library and to the chosen folder, `..`): without the same-folder step it fails at import.rs:3954 (the command errors instead of keeping the setting).
- engine `a_chosen_drive_root_is_missing_while_its_drive_is_not_mounted`: without drive_root, it fails at import.rs:4100 (no warning). With only the disk-space gate off, it fails at import.rs:4109 (the missing drive's space was read).
- engine `a_thumbnail_cache_folder_two_libraries_chose_is_not_emptied_by_one`: without the shared check, it fails at import.rs:4061 (the delete went through).
- engine `thumbnail_cache_move_runs_in_the_background`: row, refusal while running, cancel, and library switch, with no thumbnail lost. It fails on round 1's code, which returns no `job`. It passes with the other fixes reverted (it checks the job itself).
- Round 1's tests still pass. `thumbnail_cache_folder_is_chosen_per_library` now passes `wait: true` for its Move.

Checks run
- cargo fmt --all: clean.
- cargo clippy -D warnings --all-targets, lightcraft-preview and lightcraft-engine: clean. lightcraft-ui-egui `--lib`: clean. (`--all-targets` for ui-egui was not run; round 1 found it fails on main with this toolchain.)
- cargo test --lib, RUST_TEST_THREADS=2: lightcraft-engine 4051 passed, 12 ignored; lightcraft-preview 47 passed.
- cargo test -p lightcraft-ui-egui --lib, filtered to settings_dialog, notices, clear_cache, a_saved_cache_size and performance: 28 passed.
- cargo xtask layers, assets, roots: OK. cargo xtask parity: OK. cargo xtask wasm: OK, after installing the wasm32 target here; its one warning in a touched file, disk_space.rs:23 SHOW_ROW_AFTER, is also on main.
- Headless snapshot (lightcraft-cli snapshot --library, two libraries choosing one folder): Settings > Performance shows the Folder row, "Also used by <other library>" with the size-limit and Discard note, and Use Library Folder. The Move/Leave/Delete row is hidden because the folder holds no thumbnails.
Not run: full `cargo xtask ci` / `ci --quick`; the full ui-egui suite (it runs out of memory here); the Windows leg (letter case and junctions are covered there only by canonicalize, untested here); macOS; a real unmounted drive, network share or second mount (the drive-root test simulates an unmounted mount point with a plain folder); the desktop app with a real folder picker (Choose Folder… is hidden headless).

Follow-ups (not changed here)
- library.smartPreviewsLocation loses smart previews in case 1. Checked with a temporary test, not committed: the library's `Smart Previews` folder, chosen again through a link to the library, with existing = move. It held 2 valid previews; afterwards it held 0, and the reply said handled = 2, failed = []. Where, on main: crates/engine/src/cmd/previews.rs:1963 compares `new_dir == current` as paths. crates/engine/src/smart.rs:829-831 (`migrate`): `is_valid(&dst)` is true, since dst is the source itself, so `remove_file(&src)` deletes it. With existing = discard, smart.rs:823 deletes every proxy in the folder that stays in use. Only previews in the old flat layout survive a Move (they are renamed into a shard). Fix: the same `same_folder` checks, at the command and in migrate.
- crates/engine/src/library.rs open_stores (round 1's note): opening a library that is not on disk after one on disk leaves the previous disk cache attached.
- Automation roots: neither location command checks `path` against the automation write root.
- Settings polls folder status every 2 s on the UI thread (above). It could move to a worker the way `photo.smartPreview` status does.

Draft PR
Title: Choose the thumbnail cache folder per library (#903)

Body:
Fixes #903

The thumbnail cache always lived in `<library>/thumbs`. When the library sits on a network share or a slow disk, the grid waits on that drive, and the cache takes up space there. Smart previews already have a folder setting for each library. This adds one for the thumbnail cache.

This builds on #1002 by @itrycodinganditsbad (credited as co-author). It is redone on current main, keeping their design: the command, `thumbsDir` in prefs.json, `DiskCache::chosen`, and the Move / Leave / Delete choice.

What it does
- Settings > Performance > Preview cache gets a Folder row, Choose Folder… and Use Library Folder. While the folder in use holds thumbnails, it also asks what happens to them: Move, Leave or Delete. All of this calls the new command `library.thumbnailCacheLocation {path?, reset?, existing?, wait?}`, which also works from the command line, the control channel and MCP. The setting is saved per library in prefs.json. The web build keeps thumbnails in the browser and has no such setting.
- The new folder must be an absolute path that exists (or whose parent exists) and accepts a test write. It must not be inside a LightCraft library's folder (this one's or another's) or inside the folder in use. A missing drive is an error, never a fallback to the library drive. A folder made for the cache gets CACHEDIR.TAG.
- Choosing the folder in use again under another name (a link, `..`, letter case on a drive that ignores it, a bind mount, or a second mount of a share) only changes the setting. Nothing on disk is touched. The move and delete code also refuses on its own to treat a folder, or a file, as its own destination.
- The new folder is used at once. Moving or deleting the thumbnails left in the old folder runs in the background, with a row in the activity stack and a ✕ to stop it. While it runs, another folder change is refused. Opening another library or closing this one also stops it, and so does either folder going away. Thumbnails it did not handle stay in the old folder. Nothing is lost. At most 20 failures are listed by name, the rest are counted. `wait: true` runs it before the command answers.
- If the chosen folder is missing when the library opens, a notice says so, Settings shows it in red, and thumbnails stay in memory. Nothing is written to the library drive, and the folder is not made again. On Linux, macOS and BSD, the same applies when the chosen folder was the root of its own drive and that drive is no longer mounted: the empty mount point left behind is not written to. A folder that was simply emptied is not reported.
- The cache size setting and the low-disk check use the folder in use. The low-disk check skips a chosen folder that is not there, rather than measuring the drive above it.
- Libraries can choose the same folder and share its thumbnails. Each keeps the folder within its own size limit. Discard Preview Cache in one empties it for all of them, and Settings names the other libraries. While another library still uses the folder, one library can't move or delete its thumbnails (Leave works).
- Settings no longer lists the whole folder to show its size.
- The new strings are English only. The smart previews hint drops "The thumbnail cache stays in the library."

Tests
- engine: `thumbnail_cache_folder_is_chosen_per_library` (refusals, move, leave, reset, switching libraries, a render running during the change, a folder missing at open). `thumbnail_cache_folder_named_another_way_is_the_same_folder` (links to the library and to the chosen folder, `..`, folders inside libraries). `thumbnail_cache_move_runs_in_the_background` (activity row, refusal while running, stop, library switch, nothing lost). `a_thumbnail_cache_folder_two_libraries_chose_is_not_emptied_by_one`. `a_chosen_drive_root_is_missing_while_its_drive_is_not_mounted` (notice, no write, no disk-space read).
- preview: `disk_cache_makes_its_own_folder_but_never_a_chosen_one`, `disk_cache_files_move_and_go_alone`, `a_cache_folder_named_another_way_is_never_emptied`, `a_chosen_drive_root_is_not_written_while_its_drive_is_away`, `a_cache_move_stops_when_asked_and_caps_its_failures`.
- With its fix reverted, each of the alias, drive-root, low-disk and shared-folder tests fails.

Checks: cargo fmt; clippy -D warnings for preview and engine (all targets) and ui-egui (lib); lib tests for preview (47) and engine (4051); ui-egui lib tests filtered to settings_dialog, notices, clear_cache, a_saved_cache_size and performance (28 passed); xtask layers, assets, roots, parity and wasm. A headless snapshot of Settings > Performance with a folder shared by two libraries shows the Folder row, the "Also used by" hint and Use Library Folder.
Not run: the full `cargo xtask ci`, the full ui-egui suite and the Windows leg. Letter case and junctions on Windows rely on `canonicalize`, and are not tested here. I did not test a real unmounted drive, network share or second mount: the drive-root test stands in a plain folder for an unmounted mount point. ui-egui clippy with --all-targets fails on main with rustc 1.98 (`drop` of closures in existing tests). That is unrelated.

Not changed here: `library.smartPreviewsLocation` has the same "folder in use under another name" problem. Choosing the smart previews folder again through a link, with Move, deletes every complete smart preview and reports them as moved. That needs its own issue.

