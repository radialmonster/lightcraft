Review of claude/903-r2 (f32639591, 2 commits on main 376b66176), for "Fixes #903"

Verdict: NOT CLEAN

Merge with current upstream main (cc9751147, 118 commits on): does not merge cleanly. Conflicts only in docs/parity-checklist.md and docs/whats-new.md (changelog rows); the code merges.

Findings, most severe first

1. A drive root that is not mounted still gets files written into its empty mount point.
   crates/engine/src/library.rs:1413 (tidy_thumbnail_cache after attach_chosen_disk_cache); crates/preview/src/disk.rs:420 (needs_tidying) and :469-471 (take_over_old writes TIDIED, then CACHEDIR.TAG).
   Scenario: a library chose /mnt/ext (recorded as a drive root). The drive is unmounted; the empty /mnt/ext is left on the system drive. When the library opens, needs_tidying sees an untagged folder. The tidy thread then writes .lightcraft-thumbs and CACHEDIR.TAG into /mnt/ext. This breaks what the PR promises ("the empty mount point left behind is not written to"). If a mount helper finds a stale, non-empty folder, it mounts the drive at another path. The library then reports its folder missing from then on. Verified: I added a check to a_chosen_drive_root_is_missing_while_its_drive_is_not_mounted that the mount point stays empty after open. It fails, listing ["CACHEDIR.TAG", ".lightcraft-thumbs", ...]. The test misses this because it only checks that no folder appears.
   Same root cause: the tidy pass also tags a chosen folder that already existed when it was chosen and holds only cache files (an empty folder, or an empty drive root). That breaks the rule this branch keeps elsewhere: a folder that was there already is never declared a cache. Backup programs that honour the tag then skip everything stored there later.
   Fix: every write of a chosen cache, the tidy pass included, should go through the make_dir/drive_root check. Skip tidying when folder_there(dir, drive_root) is false, and don't write TAG from take_over_old for a chosen cache.

2. A stale drive-root flag can't be cleared by choosing the folder again. The folder then shows as missing for good, a false alarm.
   crates/engine/src/cmd/previews.rs:2212 (the `new_dir == current && custom == s.thumbs_dir` early return; the flag is only computed again at :2227 and :2296).
   Scenario: thumbsDirDriveRoot is saved in the library's prefs.json, but it describes the machine's mounts. Restore or move the library to a machine where that path is a plain folder, such as a container or a bind mount that was dropped. The folder is there and writable, yet the library warns "not available" at every open. Settings shows it in red and nothing is cached on disk. Choose Folder… on the same path answers "That is the folder in use: nothing was moved" and keeps the flag. Verified with a test that sets thumbs_drive_root = true on a plain folder, reopens, then chooses the same path again: the result is {"available":false,"same":true}. The user has to pick another folder and come back, or reset.
   Fix: compute is_drive_root again whenever the folder is chosen, the same one included. Better still, don't treat a saved flag as final: ask the user, or only trust it on the machine that recorded it.

3. The "another library still uses this folder" guard misses moved, renamed and restored libraries.
   crates/engine/src/cmd/previews.rs:2047 (note_thumbs_user) and :2060 (thumbs_other_users). The only callers are at :2299/:2302, inside the command itself.
   Scenario: libraries A and B chose X. Then B's folder is renamed or moved, or B is a restored copy. The list in X still names B's old path, and is_library(old path) is false, so B is dropped. Opening B never registers it again. A can now Discard (or Move) X's thumbnails with no "also used by" refusal. Settings stops naming B, so "Discard Preview Cache empties it for all of them" is no longer shown either. Only regenerable cache data is lost, but the PR and whats-new promise "One library can't move or delete the thumbnails there while another still uses the folder."
   Fix: register the library in X every time it opens with X attached and available, not only when X is chosen. Or drop the promise: the list could become a hint, with Discard of a folder that holds a users list always asking.

Nits
- The PR body, docs/background-tasks.md and the commit say closing the library stops the job. close_library (library.rs:1744) does not retire the rendered cache. In practice only quit closes, and the quit prompt cancels the task, so the claim is about the wording only.
- same_folder (disk.rs) writes a probe file into the user's folder. A crash between create and remove leaves `.lightcraft-same-*` there. That stray file also stops holds_only_the_cache from ever tagging the folder.
- The Settings refresh (performance.rs, every 2 s on the UI thread) calls thumbs_other_users. For a listed library whose prefs spell the folder differently, that calls same_folder, which writes and deletes a probe file in the shared folder on each refresh.
- On Windows, a volume mounted in a folder (C:\mnt\disk) is not detected as a drive root, so its empty folder is written while the volume is absent. The PR limits the claim to Linux, macOS and BSD, which is accurate.

Can parts be dropped without losing what #903 asks for?
Yes. The issue needs a per-library folder, a chosen folder that is never made again, the move/leave/delete choice, and the guard against moving a folder into itself (move_one deletes a source whose destination "exists"). The users registry (finding 3) protects only regenerable thumbnails and does it incompletely: it could be cut, along with the "Also used by" hint, and shared folders documented instead. Drive-root detection (findings 1 and 2) only partly works and brings false alarms; it could also be a follow-up. The background job could stay; it is sound against the library switch (the retired cache's generation stops it) and against quit (atomic per file).

PR text against the diff
Title and body match the diff except as noted: "the empty mount point left behind is not written to" (finding 1), "one library can't move or delete its thumbnails" (finding 3) and "closing this one also stops it" (nit). The co-author credit is present. No other vendors' names in the new prose. Strings are English only.

Out of scope (already in the PR body): library.smartPreviewsLocation with Move, choosing the folder in use through a link (crates/engine/src/cmd/previews.rs smart_location on main), deletes complete smart previews. It needs its own issue.

Checks run
- cargo fmt --check: clean.
- cargo clippy -p lightcraft-preview -p lightcraft-engine --all-targets -D warnings: clean.
- lightcraft-preview lib tests: 47 passed.
- lightcraft-engine lib tests filtered to thumbnail_cache, a_chosen_drive_root and disk_space, at RUST_TEST_THREADS=2: 17 passed.
- Two review-only tests in a throwaway worktree, both failing as described in findings 1 and 2; not pushed.
- No CRLF; no scratch or tool files in the diff.
- git merge-tree against upstream main (docs conflicts).
Not run: the full engine suite, ui-egui clippy and tests, the wasm check, xtask layers/assets/parity/roots, the Windows leg, a real mount/unmount or network share, and reverting the branch's fixes to confirm its own tests fail without them.
