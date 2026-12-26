Reviewed: e11e3a007f210c297bd6c30aeb4e084bc59a6e9d
Verdict: NOT CLEAN

Review of PR #6935 as a whole (claude/6935-d2, merge base cc863a3bb with upstream main). I read the newest commits most carefully.

Neighbour list (made before reading the author's report)
- DiskCache paths that store or read the byte count: put (it counts when the total is unknown, then writes), prune, clear, forget, forget_size, size, known_size, take_over_old, and get's "dropping unreadable" removal.
- Places where a chosen folder can be missing: library open (attach, tidy), the Settings probe and the "In use" row, library.clearPreviews (Clear Cache), library.info stats, the low-disk alert, set_cache_mb.
- The change itself: the check on a worker, the apply on the session thread, retiring the old cache, a failed prefs save, a folder made and then taken away, and the session changing meanwhile (library switch, a second change, a running job).
- Move/delete: shared shards (bind mount, link), the same folder by another name, a damaged copy at the destination, a drive gone midway, stop, a closed gate, a worker panic, and a waited job over the control channel vs CLI/MCP in place.
- Replies: CLI/MCP (check + apply + probe) vs the control channel (probe fields null), and the fields of the wait reply.
- Web (cfg'd out), Windows identity by canonical path, inode numbers on FAT/exFAT and network drives.
The author's report covers all of these except one: Clear Cache (library.clearPreviews) on a chosen folder that is missing. That is finding 1.

Findings

1. (Low-Medium) Clear Cache while a chosen folder's drive is unplugged stores 0 bytes for good, and the command reports success.
   crates/preview/src/disk.rs:703-718 (DiskCache::clear) lists the folder. A missing folder lists as empty (scan_noting returns Some(empty) on NotFound, disk.rs:277-284), so clear then stores Some(0). The fix for the bot's item 3 (d0a34d47a) put the rule "a missing chosen folder is not remembered as empty" only into size() (disk.rs:680), not at the root.
   Scenario: a library has a chosen thumbnail folder on an external drive, and the drive is unplugged. File > Discard Preview Cache (library.clearPreviews, crates/engine/src/cmd/library/specs.rs:2072-2076) replies ok, but nothing on the drive was deleted. When the drive is plugged back in, known_size stays Some(0): "In use" shows 0.0 MB and thumbnailCacheLocation reports bytes 0. Because put counts from 0, prune only starts after a full budget of new writes, so the folder holds its old contents plus a whole budget. I confirmed this with a throwaway test, not committed: a chosen cache with one thumbnail, its folder renamed away, clear(), the folder renamed back; size() returned 0 with 1156 bytes on disk.
   So the REVIEW reply line "A chosen folder that is missing is no longer counted as 0 bytes for good" is not fully true.
   Fix: DiskCache should never store a listing of a chosen folder that is not there. When !make_dir && !dir.is_dir(), clear() returns without touching total (or stores None), and it returns whether it cleared, so library.clearPreviews can say the thumbnail folder was not available (AGENTS.md rule 15). Test: a chosen cache whose folder is missing; clear; bring the folder back; size() must equal the bytes on disk.

Nits
- crates/preview/src/disk.rs:624-630 (ShardCheck::shared): a shard whose identity can't be read is counted as `kept`, which the help and the UI describe as "a bind mount or a link". Those thumbnails are not in the cache in use. Yet settle_thumbs_job (previews.rs:2085-2098) treats such a move as complete when done > 0, so the prepared sizes are not forgotten. No files are at risk; only the wording and the settle rule are off. Counting such a shard as a failure ("identity can't be read") would be more accurate.
- crates/ui-egui/src/dialogs/settings/performance.rs (preview_cache_section, "In use"): the probe never counts a chosen folder that is not available. The row therefore says "Counting…" for as long as the drive is away, next to the "not available" hint.
- DiskCache::set_hold (disk.rs:146-155) is a test hook in the public API, and it is called on every put and scan. Other crates' tests need it, so cfg(test) can't hide it; a feature-gated hook would keep it out of release builds.

Points checked and settled
- Size counters under concurrent writes: every store of total goes through store() under the lock and bumps changes. size() keeps its count only when changes did not move and total is still unknown. A write, forget, forget_size, prune or clear during the count discards it. No frame takes the total lock any more: Settings and thumbs_status_job use known_size.
- Files lost on a move or delete: ShardCheck compares each shard with the shard of the same name in the folder in use, by device and inode on Unix or by canonical path elsewhere. A shard missing on either side is not shared, and the root same_file check stays. move_one removes a source only when the destination is the same file or is a whole JPEG by structure. Temp names keep the cache's own shape.
- A frame waiting on a slow share: the change is checked on a worker, the apply lists no folder, and the old cache is retired off the window's thread (retire_later, or inside the job). A waited change over the control channel runs on a worker and is answered exactly once (the slot). Probe answers are kept per folder.
- CLI/MCP reply: thumbs_change_apply is make + run in place + thumbs_job_reply + probe. The fields are the same as at 59ed338c7, plus `kept`.
- A job never settled: ThumbsJobEnd guards both the worker and an unrun ThumbsWork. The session settles after every command and frame, and in thumbs_change_ended. Opening a library drops the job and retires its cache, which stops it.

Out-of-scope follow-ups
- Prune overwrites a concurrent write's accounting. crates/preview/src/disk.rs prune (the same code is on main) lists without the lock, then stores its own total unconditionally, which drops the bytes a put added meanwhile. Under busy grid rendering the count drifts low and the folder can grow past its budget. The new `changes` check from size() would fit there too.
- Opening or switching a library retires the cache in use on the UI thread (crates/engine/src/media/cache.rs attach_disk_cache / attach_chosen_disk_cache / detach_disk_cache; retire waits for a write in flight). Opening another library while a thumbnail write is stuck on a sleeping share freezes the window. Main has the same freeze for a library on a share; it is more likely now that the cache can be put on a share by choice.
- The author's own follow-ups stand: library.info calls d.size() on the command thread, and get's removal of an unreadable entry is not taken off total.

Checks run (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-preview --lib: 58 passed. My throwaway clear test failed as described above and was then removed.
- The shard-filtered tests with ShardCheck::shared forced to false: 2 of 4 failed (the two new ones), as they should.
- cargo test -p lightcraft-engine --lib -- thumb: 58 passed.
- cargo test -p lightcraft-ui-egui --lib -- thumbs_folder thumbnail_folder_probe: 6 passed.
- cargo fmt --check on preview, engine and ui-egui: clean.
- cargo clippy -p lightcraft-preview --all-targets -- -D warnings: clean.
- Hygiene: the diff has no CRLF, git diff --check is clean, and new prose names no other vendors.
Not run: clippy on engine and ui-egui, the full engine and ui-egui suites, the wasm check, cargo xtask ci, the app by hand, Windows and macOS.
