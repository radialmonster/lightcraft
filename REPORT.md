Reviewed: 2fb01c67b12fe27a0233120ec4ec7b213275d86f
Verdict: NOT CLEAN

Review of pull request #6935 (thumbnail cache folder per library, issue #903) as a whole, at claude/6935-d6, against its merge base with upstream main (cc863a3bb). I changed nothing on the branch. The two probes below were temporary tests in my worktree and have been removed.

## My neighbour list (made before reading the author's report)
Everything that touches a chosen folder or the cache's answer about it:
- DiskCache paths: put/make_shard, prune, size, clear, listed, get/read, dims, needs_tidying, take_over_old.
- The move/delete job: move_all, remove_all, the shard identity check (folder_id), the gates (OpenedFolder, the library gate).
- Engine: open_thumb_cache (library open/switch), attach_thumb_cache, set_cache_mb, thumbs_change_job/check/make/apply/ended, thumbs_status_job and its probe, the disk_space low-disk read, library.clearPreviews, library.info (d.size()), take_library_notices and thumbs_refusal, settle_thumbs_job.
- Window: the Settings probe (performance.rs), thumbs_folder::change/ask/status, control.rs on_worker, the menu and Settings Discard (app.run on the frame), ui.inspect perf (atomics only).
- Locks the window takes: DiskCache.seen, DiskCache.total, PreviewCache.generation (RwLock), PreviewCache.mem.
- Other forms: a folder that is away at open and comes back as another one; a drive swapped with no look in between; prefs.json copied or edited; an older build saving prefs.json (it drops thumbsDir: forward compatibility, not a finding); CLI and MCP (in place); web (no chosen folder); two libraries sharing a chosen folder; a library switch partway through a job; a failed prefs save.
The author's list covers these. It leaves out three paths: reads before the first look of an appearance, the old folder's Move/Delete check, and Discard and library.info on the frame. Each one gives a finding below.

## Findings

1. (P1, data of another library) Move or Delete of the folder in use never asks the rule about the folder that is at that path now.
   crates/engine/src/cmd/previews.rs:2327 takes `refused` from `s.thumbs_refusal()`. That is only the cache's last stored answer, and none exists for an appearance it has not looked at yet. previews.rs:2389 allows Move/Discard whenever that snapshot is empty. The job then deletes or moves through remove_all/move_all (previews.rs:2604-2605), and from_gate (2426) is bound to the folder found by this check, so it does not catch it either.
   Scenario, probed: library L names chosen folder D/other/thumbs and opens while it is missing (warning "not available"). Another library is then created at D/other, so its own `thumbs` is D/other/thumbs and holds one thumbnail. Nothing wrote to L's cache in between. Then `library.thumbnailCacheLocation {reset:true, existing:"discard", wait:true}` on L returns ok with handled 1, and the other library's thumbnail is gone (before=1, after=0). Move takes them away the same way. The same applies to a drive given the same letter or mount point with no look in between, and to a prefs.json copied from another library whose folder was offline at open. The bot's "major" finding still holds on this path.
   Fix at the cause: whether a chosen folder may be touched should have one answer for every path. In thumbs_change_check (which runs on a worker), take the old cache's look() (pass the Arc<PreviewCache> or DiskCache into the check) and refuse Move/Discard, and the `disk::any` listing at 2401, unless it is Usable for the folder there now. Better still, make from_gate check that the folder's identity is still the one the look admitted.

2. (P2) A chosen folder that appears after a look found it away is read, and files in it are deleted and touched, before the rule is asked.
   `shut` starts open (crates/preview/src/disk.rs:262), and look() leaves it open when the folder is away (disk.rs:366). read()/dims() only check `shut`, so a folder that appears later is read until some write, prune or status probe happens to look. get() then deletes an entry it can't decode (disk.rs:502), and brings forward the date of an old one (disk.rs:490), in a folder whose answer is not known. That breaks the rule the brief and the doc comments state: "nothing is read, written, pruned or removed there".
   Probe (preview crate): chosen cache whose rule refuses, look() → Away, the folder then made with another cache's thumbnail and one undecodable cache-named file. d.get(theirs) returns the image, and d.get(bad) deletes the bad file, with the rule asked 0 times. The PR's own tests miss this because each one puts (and so looks) before it reads.
   Fix at the cause: until the rule has answered Usable for the appearance now at the path, reads stay shut. So a chosen cache starts shut, and a look that finds the folder away shuts it too. A read miss leads to a render and its put, and that put asks, so normal use reopens the folder quickly.

3. (P2) Discard Preview Cache and library.info do chosen-folder file system work on the window's thread, which may be a sleeping share.
   library.clearPreviews (crates/engine/src/cmd/library/specs.rs:2072-2085) runs PreviewCache::clear (crates/preview/src/lib.rs:263-271) on the frame. It is reached from the menu (menubar.rs:735), from Settings (performance.rs:475, app.run), and from the control channel (not in control.rs on_worker); the PR's own test calls it with app.run (tests/thumbs_folder.rs:227). Under the generation write lock it does look() (stat, the rule's canonicalize and up to 64 ancestor stats, another stat), then a listing of every shard and one removal per file on the chosen folder. Taking that write lock also waits for every get/put in flight on the share: get_at and put_at hold the read lock across disk I/O (lib.rs:106,184). Because std's RwLock prefers writers, every frame's memory read then queues behind it. library.info's `"bytes": d.size()` (specs.rs:2024) lists a chosen folder on the frame whenever it is not counted, for example after a move (forget_size); it runs from the control channel and from the bug report (bug_report.rs:358).
   On main these paths only touched the library's own folder. The PR points them at a folder chosen because it is on another drive or share, and its own docs promise "a sleeping share never holds a frame" (docs/background-tasks.md). The author's report lists this as a follow-up. It is behaviour this pull request adds, so it is a finding.
   Fix: on the frame, bump the generation and clear memory only. Run DiskCache::clear on a task, with an activity row, and answer when it ends, as thumbs_folder::ask does. For a chosen folder, library.info should report known_size/partly_counted, or count on a worker, not size().

4. (P3) The folder made for a refused change is tagged before the change is accepted, and the refusal does not say so.
   previews.rs:2413-2417 makes and tags new_dir in the check. A later refusal (session changed, prefs.json not saved: thumbs_change_make, previews.rs:2529,2535) answers only "try again" or the save error. The person, or the automation that named a new path, is left with a folder they named that now carries CACHEDIR.TAG. Backup programs skip anything later put in it, and nothing says so outside What's New.
   Fix: tag only once the change is made (in the job or retire worker after the save succeeds), or name the folder made and left in the refusal text.

## Nits
- Identity off Unix (disk.rs:1020-1032, FolderId::Path with created()): when a file system gives no creation time (None) or a fixed one (some SMB servers report 0), two drives at one letter look the same again. That is d5's behaviour, and the author notes it. Identities that change on their own (CIFS with noserverino, FUSE without use_ino, or a creation time a server derives from ctime/mtime) cause new "appearances": extra asks, and writes skipped while Checking. If the identity changes between the two stats in one look(), that look stores nothing, so such a folder can stay Checking for a long time. No data is lost.
- Library open runs the first look on the window (library.rs:979), along with same_file at prefs reading and thumbs_unavailable's is_dir. The open holds the window by design (with the "Opening library…" message), so I don't count it as a finding. With a chosen folder on a sleeping share, the open now also waits for that share.
- Temp files `<hex>.tmp…` of another library sharing a chosen folder count as cache files, so this library's prune or clear can remove them. The other write just fails, which is harmless.

## Regression pass (whole diff against main, existing code only)
- library.clearPreviews: main always answered ok. Now it is an error when the attached cache did not clear completely: on the library's own folder too, for example a file that can't be removed, an unreadable shard, or a gate closed by a share mounted over the library (#3240). It is also refused, with nothing discarded, while a move into the folder runs. All intended by the issue and the reviews. A refused chosen folder is detached, so Discard answers ok without touching it (intended).
- DiskCache listing for the library's own folder: an unreadable entry or shard now makes the total partial (known_size None, Settings "at least"), where main showed the found total. Intended. Shard and name filters are unchanged for Place::Library. Old temp names (tmpThreadIdN) still match.
- put/prune/size/clear on the library's own folder: look() is Usable with no file system work. size() now lists without the total lock and keeps the count only if nothing changed. Results are the same as main for a single caller.
- needs_tidying/take_over_old: unchanged for the library's own folder; a chosen folder is never tidied (intended).
- disk_space: same folder as main for the library's own folder. A missing or refused chosen folder is not measured (intended).
- set_cache_mb, library open with no thumbsDir in prefs: same as main. A thumbsDir naming the library's own thumbs is the default (intended).
- smart::check_writable (shared with smart previews): a probe made but not written is now removed. Only the failure path changes (intended).
- Open (prefs.json): relative or in-library values are refused with a warning and the library runs memory-only (intended).
No unintended difference found in code main already has.

## Root cause
Newest commit 2fb01c67b, checked on its own terms:
- Lock held across a look (d5 finding 1): removed at the cause. look() (disk.rs:354-397) holds `seen` only to copy or store values. take_refusal/refused never wait, and the held-look tests prove it (a_look_held_on_a_share_holds_nobody_else; the engine notices test). Not a symptom fix.
- Drive swap at one letter off Unix: fixed at the identity, with the limits noted above.
- Cleanup racing a retry: the cause (a delayed removal) is gone, not guarded. The trade-off is finding 4.
- Shared status look: the reply is rebuilt from the session when the look ends, for the same library and folder. Correct.
The deeper cause behind findings 1 and 2 is that the rule's answer is a property of the cache's own write/list path (look() inside make_shard/listed), not one gate that every path to the folder goes through. Reads go by a flag that starts open. The change check goes by a snapshot of the last stored answer. Each round has added the answer to one more path (writes, then listings, then reads after a refusal), and each round a reviewer has found another path. Remove it at the place: one "admitted for this appearance" state that starts closed, which reads, the change check (Move/Delete/any) and the job's gate all require. That needs no list to keep in step.
Finding 3's cause is the same pattern as the d4/d5 window waits: file system work on a lock or thread the window uses. This time it is in the command layer (Discard and library.info run in place on the frame), which the d6 fix did not reach.

## Checks run
- cargo test -p lightcraft-preview --lib: 67 PR tests passed (my temporary probe failed as described, then was removed).
- Engine probe (temporary, removed): zz_probe_delete_of_a_folder_not_asked_about failed: handled 1, the other library's thumbnail deleted.
- cargo test -p lightcraft-engine --lib thumb / clear, and cargo test -p lightcraft-ui-egui --lib thumbs_folder (RUST_TEST_THREADS=2): engine thumb 67 passed, engine clear 55 passed, ui-egui thumbs_folder 5 passed.
- cargo fmt --all -- --check: clean. Diff has no CRLF and no scratch files.
## Not run
clippy (the author reports it clean on the touched crates; I did not re-run it), the wasm check, the full suites, Windows and macOS runs, the app by hand. The creation-time identity was judged by reading only.
