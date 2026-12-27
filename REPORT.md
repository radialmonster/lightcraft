Reviewed: 43913c25ec7bcc9f4b161855eaa41b4f6e38e4cf
Verdict: CLEAN

Review of PR #6935 as a whole (claude/6935-d3, merge base cc863a3bb with upstream main). The newest commit, 43913c25e, answers claude/report-6935-d2-review and was read with the most care. Earlier commits up to e11e3a007 were reviewed in d2-review; I re-ran the regression pass over the whole diff against main.

Neighbour list (mine, made before reading the author's report)
- DiskCache paths that list, count, store or clear: put (count when the total is unknown), prune, size, clear, known_size, forget/forget_size, take_over_old, get's unreadable-entry removal; the free functions any/stats/move_all/remove_all.
- Where the folder can be away or unreadable: missing (unplugged drive, unmounted share), present but read_dir fails (permission, a stale share answering stat but not readdir), a shard that can't be listed, gone midway through listing, gone midway through removal.
- PreviewCache::clear callers: library.clearPreviews (menu File > Discard Preview Cache, Settings Clear Cache, CLI, MCP, control channel), the web wire's cache.clear(), tests.
- What the UI does with the Ok/Err of library.clearPreviews: status line, success toast, the new error toast, texture invalidation by generation.
- A retired or memory-only cache (relative folder, a cache unhooked during a move), the library's own folder (make_dir) missing, the write gate closed (#3240).
- Clear Cache while a move into the new folder is running (size re-counted afterwards?).
- Settings In use row: probe available false vs a known size vs Counting, wasm.
- ShardCheck: identity unknown on either side, the cache of the last shard, non-thumbnail files in a shard, progress counts, settle_thumbs_job's "incomplete" rule, Windows identity by canonical path.
- The test-support feature: release builds, wasm, clippy with and without it.
The author's list covers all of these except the "present but cannot be listed" form (finding 1, low) and the "gone midway through removal" test (nit 1).

Regression pass (code main already has; inputs whose result differs from main)
- DiskCache::put/prune/size/clear: away() is false for the library's own cache (make_dir short-circuits, no extra stat), so listed() == scan() and every result equals main for every library without a chosen folder. Differs only for a chosen folder: intended (#903).
- PreviewCache::clear / library.clearPreviews: returns Ok exactly as on main for the own folder, a memory-only cache, a retired cache and a closed gate. Err only for a chosen folder that is away: intended.
- ui-egui app.rs: the new toast fires only on Err of library.clearPreviews; the success toast is unchanged. Texture caches key on generation, which clear() bumps on both paths.
- library open / attach / set_cache_mb: with no thumbs_dir in prefs.json every branch is main's (attach_disk_cache with the library gate). Differs only with a chosen folder: intended.
- disk_space: thumb_cache_dir() equals main's library thumbs_dir when no folder is chosen; folder_changed only on a change: intended.
- smart.rs check_writable: also removes a probe that was made but not written (full drive): intended, also helps smart previews.
- activity.rs: doc string only.
No unintended difference found.

Findings

1. (Low) A chosen folder that is there but cannot be listed is still cleared and counted as empty, and Clear Cache says it succeeded.
   crates/preview/src/disk.rs:448-464 (away/listed) with disk.rs:486-493 (scan_noting returns an empty list for any read_dir error except NotFound) and disk.rs:468-470 (scan drops the `unlisted` reports). listed() only asks is_dir(). Scenario: the chosen folder is on a share whose mount still answers stat but whose readdir fails (stale SMB/NFS session, EIO/EHOSTDOWN), or whose permissions were changed on another machine (EACCES); also a single shard that can't be listed. Discard Preview Cache then stores Some(0), returns true and the UI shows "✓ Discard Preview Cache" though nothing was deleted; once the share answers again the cache starts from 0 and can grow past its limit by its old contents. It is the same class of input the commit set out to fix ("a listing that says nothing of what the folder holds"), just outside its is_dir() limit. Main has the same behaviour for the library's own folder, so it is not a regression, and it needs an unusual mount state; hence Low.
   Root-cause fix: let listed() go through scan_noting with an `unlisted` that records any error; return None for a chosen cache when the folder itself could not be listed, and when only shards could not be listed store None (unknown) instead of the partial sum and have clear() return false. Test: inject a listing error through the existing hold/FOLDER_ID style hook (root ignores permissions, so chmod can't be used in CI containers).

Nits
1. crates/preview/src/disk.rs:749-753 (clear's end check "a drive unplugged while its files were removed") is not covered: with it reverted to `store(Some(0)); true` all 60 preview tests still pass (I ran it). A hold at the removal loop, or a rename from the "scan" hold after listing, in clearing_a_missing_chosen_folder_is_said_and_forgets_nothing would cover it.
2. crates/engine/src/cmd/library/specs.rs:2079-2082: when `dir` is empty (unwrap_or_default) the message reads "folder  is not available"; unreachable today since !cleared implies a disk cache, so cosmetic only.

Reply lines checked
- PRRT_kwDOU1ac_M7JK9Sb (shared shard): true. ShardCheck::check (disk.rs:943-968) returns Shared on equal identity, Unknown (left, counted as a failure with its reason via Handled::leave, disk.rs:846-853) when either side can't be read, Apart otherwise; both move_all (disk.rs:1028-1035) and remove_all (disk.rs:1148-1157) use it; failures make settle_thumbs_job treat the move as incomplete (previews.rs:2090), and the Settings "left in" hint shows on failedCount.
- REVIEW line "a chosen folder that is missing is never counted, pruned or cleared as an empty one": true for a missing folder (put, prune, size, clear all go through listed()); see finding 1 for a folder that is there but unreadable.
- d2-review finding 1 (Clear Cache on an unplugged chosen folder): settled at its root in DiskCache, on every surface (engine Err, so CLI exit, MCP and control channel; app status + toast). d2-review nits 1-3: settled (unknown identity is a failure; In use says "folder not available"; set_hold is cfg(test)/feature test-support, enabled only by ui-egui's dev-dependency).
- Corrected PR body paragraphs and the What's New / parity sentences match the code.

Out-of-scope follow-ups
- crates/preview/src/disk.rs clear(): with the write gate closed it removes nothing and returns true (#3240 path), so Clear Cache says ✓. Predates the PR (the author lists it too).
- crates/preview/src/disk.rs folder_id (non-Unix): identity is std::fs::canonicalize, which fails on some virtual/RAM/cloud drives on Windows; on such a drive every shard of a move into a folder that already has shards is now a failure (left in place, reported) rather than silently kept. Safe, but such moves never work; a handle-based file-index identity would fix it.
- Clear Cache while a background move into the new folder runs reports ✓ and the move then refills the folder (its size is re-counted after the move, so no budget drift).

Checks run (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-preview --lib: 60 passed.
- Reverted listed() to plain scan(): 3 tests fail (gone-while-listed, counted-once-back, clearing-a-missing-folder), as they should.
- Reverted only clear()'s end check: all 60 pass (nit 1).
- cargo test -p lightcraft-engine --lib -- thumb discarding clear: 115 passed.
- cargo test -p lightcraft-ui-egui --lib -- thumbs_folder clear_preview: 18 passed (includes settings_says_when_the_chosen_thumbnail_folder_is_away).
- cargo fmt --check on preview, engine, ui-egui: clean. git diff --check: clean; no CRLF; no other vendors' names in the new prose.
Not run: clippy (any crate), the wasm check, the full engine and ui-egui suites, cargo xtask ci, the engine/ui tests with the fix reverted, the app by hand, Windows and macOS.
