Reviewed: edc20cf63bbb95972f41339f52b8e2a7a1a06205
Verdict: NOT CLEAN

Review of PR #6935 (thumbnail cache folder per library, issue #903) as a whole at claude/6935-d5 against merge base cc863a3bb; newest commit edc20cf63 (answers the d4 review) read with care. 4dd6fde02 was reviewed in d4; its points were rechecked here.

Neighbour list (made before reading the author's report)
- The chosen cache's new look(): every write (make_shard), every listing (first count in put, prune, size, clear), reads and dims (shut flag), the status probe (worker), library open (open_thumb_cache), re-attach after a change (attach_thumb_cache) and on a cache size change (set_chosen_disk_cache_bytes).
- What the window reads of it: take_library_notices -> take_refusal every frame (notices::logic); thumbs_refusal() -> refused() from the Settings change (thumbs_change_job) and the low-disk check (check_disk_space). Each of these takes the cache's `seen` lock.
- Folder identity across platforms: dev+ino on Unix, resolved path elsewhere (Windows drive letters, mapped drives).
- Partial count: put, prune, size (library.info bytes over the control channel), known_size (frames, status bytes), partly_counted (Settings row), clear, forget.
- Pending removal list: push from the window (thumbs_change_make), the removal thread, the claim in the check worker; two refusals of the same folder; a claim while the removal works.
- Status-only requests: shared look keyed by library/folder; a request that joins after a change of job or bytes.
- Library switch with a late refusal pending; CLI/MCP printing warnings; web (no chosen folder).
The author's list has all of these except the window's frame lock on `seen` (they note the rule is "asked under the cache's own lock" but not that the window takes that lock every frame), and it lists the Windows identity gap as a follow-up although it is code this PR adds.

Findings
1. (Major) The window waits on a write's look at a chosen folder on a sleeping share. crates/preview/src/disk.rs:339-365 (DiskCache::look) holds the `seen` mutex while it stats the folder (dir_id, disk.rs:968) and, on a new appearance, while it runs the rule (thumbs_admit -> thumbs_refused, crates/engine/src/cmd/previews.rs:2002: canonicalize plus up to two stats on each of up to 64 folders above it, on the share). Every thumbnail write takes that path (make_shard, disk.rs:571). The window takes the same mutex every frame for a chosen folder: crates/engine/src/library.rs:2115-2116 (take_library_notices -> DiskCache::take_refusal, disk.rs:368), called by crates/ui-egui/src/panels/notices.rs:77 each frame; also refused() (disk.rs:374) from thumbs_change_job and check_disk_space once the folder was refused. Scenario: a library whose thumbnail folder is on a NAS share; the share sleeps (or comes back and is slow to answer) while the grid renders thumbnails; a write's look hangs in stat/admit with `seen` held; the next frame blocks in take_library_notices until the share answers. This is the kind of wait the maintainer's main finding forbids ("no file-system work and no cache lock wait on the UI thread"). Proved here with a scratch preview test (removed after): an admit that blocks, a put on another thread, then take_refusal() from a third thread: no answer within 2 s (FAILED as described). Root-cause fix: never hold `seen` across file system work: read dir_id and run admit outside the lock, then store the result under the lock only if no other look stored a newer one (a sequence number); keep the news and the reason where the window reads them without waiting (an AtomicBool "news pending" checked before locking, and a lock that is only ever held for the copy). Test: admit held on a writer thread, take_refusal(), refused() and a Session frame (take_library_notices) answer within the bound.
2. (Minor, Windows) A drive swapped at the same letter between two writes is not seen as a new appearance, so the rule is not asked and the other drive's folder is written and pruned. crates/preview/src/disk.rs:968-979 (dir_id) uses the resolved path off Unix, so look() (disk.rs:345) sees the same id for E:\Cache on drive X and on drive Y. Scenario: Windows, chosen folder E:\LC\cache on drive X; with the app idle, X is unplugged and Y, which holds a library at E:\LC, is plugged in and gets E:; no write looked while X was away; the next write lands in Y's library folder and prune can delete cache-named files there. The author lists it as a known limit, but it is in the look() this PR adds, so per the review rules it is a finding. Fix at the identity: off Unix add a stable property of the folder itself that std gives on stable Rust, e.g. its creation time (Metadata::created) next to the resolved path in FolderId for dir_id, so another drive's folder at the same path reads as another appearance; test with a FOLDER_ID-style override or by removing and recreating the folder between two looks without a look in between.

Root cause
- Late refusal (d4 finding 1): the cause was that the rule was asked once by the open and never by the cache that resumes writing on its own. Moving the rule into the chosen DiskCache and asking it per appearance (identity change, or after being seen away) removes that cause; I could not reach a write into a refused folder by another path on Unix (put, prune, clear, read and dims all go through look or the shut flag; Move/Delete use thumbs_refusal). Two gaps remain at that new place: the lock it holds during file system work (finding 1, a new fault the fix brought in) and the identity it uses off Unix (finding 2).
- Partial count (d4 finding 2): settled at the root; the total now serves accounting and the `partial` mark serves display. Checked: library.info size() returns the stored count without listing; Settings says "at least".
- Pending-removal lock (d4 finding 3): settled at the root for the list itself (no file system work under UNMAKING; the claim waits on a condvar off the window). The same mistake, file system work under a lock the window takes, was then made again in the same commit in DiskCache::look (finding 1).
- Status test (d4 finding 4): the hold now sits in DiskCache::look; settled for a frame that looks through the cache (see nits for what it does not see).
- The five notes of wanikhawar (written at 43913c25): each settled at its cause at this head; reply lines below.

Nits
- crates/ui-egui/src/tests/thumbs_folder.rs (status test): the hold is in DiskCache::look only. A half-right fix that probes on the frame with thumbs_unavailable (is_dir) or disk::any, not through look(), still passes. Holding through the reader hook or asserting no file system work on the frame (e.g. a chosen folder whose look is held and whose path is also checked by a counting hook) would make it say what it claims.
- crates/ui-egui/src/thumbs_folder.rs:128-131: a status request that joins a running look gets the first request's status snapshot (job, bytes); a request that comes after a Discard or after a job ended, with the same library and folder, can be answered with the older job/bytes. Add the job id/state and known bytes to the key, or rebuild the cheap part of the status per waiter.
- crates/preview/src/disk.rs:344: every write now takes the `seen` mutex for its stat, so concurrent thumbnail writers to a chosen folder serialize on it (was an is_dir without a lock). Goes away with the fix to finding 1.
- The report says the first-sight rule from library.info's size() is "path-only"; it is not: inside_a_library canonicalizes and stats catalog files in up to 64 folders above.

Design question of the brief (a plainer design)
- The pending-removal list (UNMAKING, claim_unmaking, the condvar, UnmakeHold, unmake_thumbs_folder and its two tests) exists only because a folder the check made is removed in the background when the change is then refused. Leaving that empty, tagged folder in place on refusal (the maintainer offered this) or not making the folder at all (Settings picks an existing folder; the command refuses a path that is not a folder) gives the same safety and removes all of it, plus the retry/claim races reviewed in three rounds. I found no fault reachable in the present form: the window allows one check at a time (thumbs_folder.rs checking()), and the claim covers the retry; so this is not a finding.
- A marker file naming the owning library would not remove the per-appearance look (the folder still has to be read when it appears), and libraries may share a chosen folder; it would replace the 64-folder ancestor walk in admit by one file read, which would also make finding 1's window shorter. Not needed for safety once finding 1 is fixed.
- The shared status look and the partial count are small and justified.

Regression pass (inputs whose result differs from main; whole diff)
- library.clearPreviews, library's own folder: all removed -> success as main; failed removal, unlistable shard, closed gate (#3240) -> now an error with counts (main: silent success). Intended (review item, issue). While a Move into the folder runs -> refused (new job kind). Memory-only/retired cache -> success as main.
- DiskCache put/prune/size, own folder: complete listing -> as main; listing that missed something -> same stored total and same number of listings as main, but known_size None and Settings "at least N MB" (main showed the short total as the size). Intended.
- DiskCache get/dims, own folder: unchanged (shut never set; .jpg old-name fallback kept for the library place only, chosen folders never read old names).
- Opening a library: main ignored thumbsDir. Now: absolute outside any library -> used; inside this or another library, or relative -> refused with a notice, memory-only; missing -> notice, memory-only, asked when it appears; the library's own thumbs by absolute path -> default. Intended.
- Low-disk check: own folder unchanged; chosen folder missing or refused -> not measured. Intended.
- smart::check_writable: a probe file left by a failed write is now removed. Intended, harmless.
- Notices: new ThumbnailFolder heading. activity.rs: doc line only.
- Control channel: library.thumbnailCacheLocation goes through thumbs_folder::ask (worker); every other id unchanged.
No unintended difference from main found beyond the findings above.

Reply lines for the maintainer's notes (all settled at edc20cf63)
PRRT_kwDOU1ac_M7JQZBG: Fixed: a status-only control request builds the status on the frame without touching the folder and looks at the folder on a worker; requests that arrive while that look runs share it. CLI and MCP still answer in place.
PRRT_kwDOU1ac_M7JQZBL: Fixed: a folder made for a refused change is listed as pending removal, and a later change that takes the same folder claims it first (waiting for a removal already working on it), so the cleanup never removes a folder a retry has put in use.
PRRT_kwDOU1ac_M7JQZBN: Fixed: a move that kept thumbnails (a shard shared with the new folder) counts as incomplete, so what was prepared is forgotten and prepared again; shared shards are still left untouched.
PRRT_kwDOU1ac_M7JQZBP: Fixed: a temp file left because its shard's identity can't be read is recorded as a failure with the reason and is not counted as a thumbnail.
PRRT_kwDOU1ac_M7JQZBR: Fixed: the test waits for the new folder to be in use with a bounded poll, checking no answer arrives meanwhile, before asserting the move is still pending.
The coderabbit threads (PRRT_kwDOU1ac_M7JORJ8, _JORJ-, _JORKA, _JORKE, _JORKI) are the same five points and are settled the same way; the author's reply lines for them are true, except that the status test proves less than said (nit 1).

Out-of-scope follow-ups (main does the same in code this PR does not change)
- Two app instances on one library: the last prefs.json writer wins for every setting (library.rs save_prefs).

Checks run (RUST_TEST_THREADS=2, at edc20cf63)
- cargo test -p lightcraft-preview --lib: 65 passed, plus my scratch probe for finding 1, which FAILED as described (removed after).
- cargo test -p lightcraft-engine --lib -- thumb discarding clear disk_space missing preview_cache smart: 354 passed.
- cargo test -p lightcraft-ui-egui --lib -- thumbs_folder clear_preview settings_draws settings_says thumb_cache: 19 passed.
- rustfmt --check on the four main changed files: clean. No CRLF in the diff; no other vendors' names in it.
Not run: clippy, the wasm check, reverted runs of the author's new tests (the author reports them; not repeated), the full suites, cargo xtask ci, Windows (finding 2 is from reading), macOS.
