Independent review: claude/903-thumbs-folder at b060258aa2a207af2e11fe46fcb202d3b867d151 (Fixes #903), against storytold/lightcraft main.

Verdict: NOT CLEAN

Findings, most severe first

1. Moving to the folder in use under another name deletes every thumbnail and reports them as moved.
   crates/engine/src/cmd/previews.rs:2062 compares the old and new folders as plain paths. crates/preview/src/disk.rs:597 (move_all) removes the source when the destination file "is already there".
   Scenario: the library's cache is <lib>/thumbs. Call library.thumbnailCacheLocation {path: "<symlink to lib>/thumbs", existing: "move"}. The same folder can also be named in different letter case (macOS, Windows), through a junction, or through a second mount of a share. The folder isn't refused as the library's own (same_dir is checked only against the library folder). The early return misses. move_all then sees each destination as an existing file, which is the source itself, and deletes it. I ran this as a temporary test on Linux: the result was {"handled":3,"failed":[]}, and 0 thumbnails were left on disk. The toast would say "moved 3". With existing: "discard", remove_all(current) at :2093 empties the folder now in use, for the same reason.
   Root-cause fix: decide "same folder" with crate::library::same_dir (canonicalized) for the early return. Also refuse, or treat as Leave, a new folder that is the old one or is inside it. In move_all, never remove src when dst is the same file (compare canonical paths, or the file identity). Add a test for a symlinked spelling.

2. A drive root chosen as the folder still gets written when its drive is unmounted, on Linux and other systems with fixed mount points.
   crates/preview/src/disk.rs:344 (make_shard) and crates/engine/src/cmd/previews.rs:2004 (thumbs_unavailable) both decide "available" by dir.is_dir().
   Scenario: an external disk is mounted at /mnt/ext (fstab, or a fixed /media path), and the person chooses its root /mnt/ext as the cache folder. When the disk is unplugged, /mnt/ext is still there as an empty folder on the system drive. The library opens with no warning and Settings shows the folder as available. Shards are created and thumbnails written onto the system drive, and they are hidden under the mount once the disk comes back. The PR says "nothing appears at the drive's mount point", but that holds only for a folder below the root.
   Fix: when the folder is chosen, record something that identifies it, such as a marker file written into it (CACHEDIR.TAG or the existing .lightcraft-thumbs) or its device id. Treat the chosen folder as unavailable while that marker is missing, both at open and in make_shard.

3. Changing the folder blocks the interactive thread for as long as the files take to move, with no progress and no cancel.
   crates/engine/src/cmd/previews.rs:2077 (stats over the whole old folder, even when existing is given) and :2092 (move_all / remove_all). The Settings button calls this synchronously through app.run.
   Scenario: the case #903 is about. A library on a network share has tens of thousands of thumbnails. Choose Folder… with "Move them" copies every file across the network on the UI thread, and the app freezes for minutes. If the share drops partway through, every remaining file fails one by one, and each failure string is returned in "failed".
   The smart-previews location command has the same design, so this is a precedent rather than a new pattern. Still, it costs on an interactive path. Fix: switch the folder at once, run the move or delete as an activity-stack job (docs/background-tasks.md) with progress and cancel, and cap the failure list.

Nits
- Two libraries that choose the same folder each count the whole folder against their own budget, and each prunes it to that budget. The smaller budget wins, and Discard or Delete from one library removes the other's thumbnails. Choosing another library's default <lib>/thumbs is also allowed (crates/engine/src/cmd/previews.rs:2067 checks only is_library on the folder itself). Only cache contents are lost, since files are content-keyed. Still, say so in the hint or the docs, or refuse a folder that is another library's thumbs.
- A folder inside the library other than thumbs (for example Originals or Smart Previews) is accepted as the cache folder. Consider refusing folders inside the library folder.
- thumbs_location_json calls d.size(), which lists the whole folder the first time Settings opens. It also calls is_dir on the chosen folder every 2 s while Settings is open, and on a dropped SMB share each call can stall the frame. The smart-previews row does the same.
- In the Settings row, "Existing thumbnails" is hidden when bytes = 0, but the Move/Leave/Delete choice kept in egui memory is still sent.

Out-of-scope follow-ups
- Smart previews have the same same-folder alias check. Title: "library.smartPreviewsLocation: a folder in use named another way is treated as a new one". main crates/engine/src/cmd/previews.rs, smart_location ("if new_dir == current"). Scenario: choose the current smart-previews folder through a symlink or with different letter case, with existing = move or discard. I did not check what crate::smart::migrate then does.

PR text against the diff: it matches the diff (command, prefs key, retire-before-move, CACHEDIR.TAG, notice, red path, size and low-disk using the folder in use, English-only strings, removed hint sentence). The exception is the "nothing appears at the drive's mount point" claim (finding 2). The new prose names no other vendor. No CRLF, no whitespace errors, no scratch files, and the commit is limited to #903.

Repo rules: no panics or unsafe added, strings are English through tr, the UI follows the smart-previews row (registered ids, error colour plus a text hint). The command has no MCP write-root check, but none of the existing location commands has one either. No cache, process or look version changed.

Checks run
- cargo fmt --check: pass.
- clippy -D warnings, --all-targets, on lightcraft-preview and lightcraft-engine: pass. clippy -D warnings on the lightcraft-ui-egui lib: pass.
- Lib tests: lightcraft-preview 44 passed. lightcraft-engine 4047 passed, 12 ignored, at RUST_TEST_THREADS=2.
- Reverted DiskCache::chosen to make its folder: thumbnail_cache_folder_is_chosen_per_library and disk_cache_makes_its_own_folder_but_never_a_chosen_one both fail. With it back, both pass.
- Temporary probe test for finding 1 (not committed): it confirmed the thumbnails are deleted.
- cargo xtask layers, assets, roots: pass. cargo xtask wasm: pass (after installing the wasm32 target). The performance.rs wasm warnings are also on main.

Not run
- cargo xtask parity: timed out after 590 s, result unknown.
- The full cargo xtask ci, ui-egui tests, the Windows leg, and macOS or FAT/exFAT volumes.
- The app with a real folder picker, network share or unplugged drive.
