Reviewed: 15ceb3c172e04d16f92a6b8b127b22016ac782d6
Verdict: CLEAN

PR #6935 (#903), step w5: only commit 15ceb3c17 on top of df3125fc5, judged against the maintainer's 2026-12-29 thread PRRT_kwDOU1ac_M7J6VU7 (disk.rs:519).

Neighbour list (mine, before the author's): DiskCache::read (get), dims (loupe view_render_kept on the UI thread, prep.rs:998 on a worker, PreviewCache::dims/stored_dims lib.rs:127/135), look (attach thread cache.rs:191, move job previews.rs:3133, writable before every write, disk_space.rs:162), readable() callers (engine tests import.rs), the old-name (.jpg) path of the library's own folder, get's date touch and unreadable-file removal. The author's list matches; nothing missing.

Regression pass (inputs that differ from df3125fc5): a chosen folder replaced at its path after a successful look: get/dims now miss (intended). A look whose folder is created by the claim itself, or whose identity can't be read: reads stay closed until the next look (before: open); harmless, the folder is empty then and the first write looks again. Library's own folder: unchanged (no identity check). Unix/Windows identity arms unchanged; `shut` gone from the whole repo (grepped, cfg arms included).

Root cause
The read side bound ownership to the path, not to the folder: `shut` was one bool saying the last look found something ours at this path, so a folder swapped in afterwards was read. The commit stores the identity the look proved and checks it right after each opened file, removing the separate flag rather than adding a check beside it; get and dims share it, and writes already look per change. I found the same cause independently; no other read path of a chosen folder bypasses readable_as.

Maintainer's "Keep filesystem probes off the UI thread" (decided):
- dims reaches the UI thread only through view_render_kept (detail.rs:1412), and only when zoomed on an unedited raw whose main render is up and whose matched JPEG is not already wanted; the `||` short-circuits on renderer.wanted(QuickFull)==key, so after a hit the next frames do not call it.
- The PR before this commit already did file work there in a chosen folder: is_real_dir on the shard, open_entry and a header read (disk.rs dims at df3125fc5, ~590-605).
- The added identity read (two metadata calls on Unix, canonicalize+metadata on Windows) runs only after a successful open in the same folder, i.e. once per hit transition, never on a miss frame. It adds no new hang exposure (the share just answered the open) and no per-frame cost in ordinary use. So it does not break the sentence in substance; the pre-existing UI-thread header read is the real item (New issues).
FAT/exFAT/network: Linux vfat/exfat give directories inode numbers that can change after the inode is evicted; then reads miss, a re-render follows, its put runs writable() -> look(), which proves the new identity. Not misses forever. Between the two identity reads inside one look the inode is pinned, so a look still proves. SMB/NFS: server inode numbers stable per mount.

Findings: none.

Notes
- Reply text for PRRT_kwDOU1ac_M7J6VU7 is true of the code (disk.rs:552, 623).
- Windows identity is canonical path + creation time: two folders with equal creation times at one drive letter look the same (from earlier rounds, not this commit).

New issues (not blocking)
- Loupe size read on the UI thread: zoom in on an unedited raw with a chosen thumbnail folder on a slow share; on a frame where the view render is not wanted yet, view_render_kept opens and reads a cache file header on the UI thread (detail.rs:1412 -> session.rs:805 -> disk.rs dims). Should: ask on a worker or keep sizes in memory from the worker's put/read. Main has it for the library's own folder; the PR extends it to chosen folders.
- Window between look and change in get (date touch, unreadable-file removal): author listed; main has no chosen folders.

Checks run: cargo test -p lightcraft-preview --lib at RUST_TEST_THREADS=2: 72 passed. New test with disk.rs reverted to df3125fc5: fails at tests.rs:2254. cargo fmt --check -p lightcraft-preview: ok. rustup update stable; cargo +stable clippy -p lightcraft-preview --all-targets --all-features -D warnings (1.101.0): clean. No CRLF in the diff.
Not run: engine and ui-egui tests, desktop clippy, wasm check, xtask ci (only lightcraft-preview changed, public API unchanged).
