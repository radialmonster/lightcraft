Reviewed: 4dd6fde0225f7a8ea49b44ed37a6b528a0d0b8b2
Verdict: NOT CLEAN

Review of PR #6935 (thumbnail cache folder, issue #903) as a whole at claude/6935-d4 against merge base cc863a3bb, newest commit 4dd6fde02 read with care.

Neighbour list (made before reading the author's report)
- Rule for a chosen folder: the command's check; library open; every later re-attach (cache size change, attach after a change); a chosen folder that is missing at open and comes back later (the chosen cache resumes writing on its own); status / Settings In use row; Move/Delete of the folder in use; low-disk measurement; Use Library Folder; prefs.json re-saves; web.
- DiskCache listing used by put, prune, size, clear; library.info bytes (size() on the command's thread); Discard from the menu, Settings Clear Cache, CLI, MCP, control channel; a running Move or Delete job; a closed library gate (#3240); a retired cache.
- Waited reply: window control channel, CLI/MCP in place, the non-wait reply; another library opened meanwhile.
- Pending cleanup list: the check worker (claim), the UI thread (push from thumbs_change_make), the removal thread; a removal on a slow share.
- Status-only request: control channel, CLI, MCP; repeated polling.
- Tests' waits.
The author's list covers all of these except the chosen cache coming back after a missing-at-open, which the author lists as a follow-up (finding 1), and the cost of a listing that is never stored (finding 2).

Findings
1. (Major) The open-time rule is bypassed by a chosen folder that is missing when the library opens. crates/engine/src/library.rs:1336 computes thumbs_refused once; for a path that is not there, inside_a_library (crates/engine/src/cmd/previews.rs:2087) finds no library above it, so library.rs:1416 attaches the chosen cache, and DiskCache::put/make_shard (crates/preview/src/disk.rs:406, 463) write as soon as the folder is there again. Scenario, run here as a scratch test: library A's prefs.json names /drive/other/thumbs while /drive is unmounted; A opens with no refusal; the drive comes back holding library "other"; the next thumbnail write lands in other/thumbs (put returned true; prune and Discard would act there too). The author lists this as a follow-up, but it is code this PR added (the chosen cache that resumes on its own), so it is a finding. Fix: give the chosen cache a check the engine supplies (thumbs_refused for its library), run when the folder is first seen again after being away (once per appearance, not per write); refused then = stays memory-only and the warning is raised, as at open. Test: the scenario above.
2. (Medium, regression against main) A listing that missed one shard is never stored as the total, so every later write lists the whole folder again. disk.rs:421-432 (put), 733 (prune), 755 (size): with one unlistable shard (another user's permissions on a shared drive, a damaged entry) known_size stays None for good, and each put() runs a full listing; on main the first listing was stored and later writes cost nothing. Checked here with a scratch preview test: after three puts with one unlistable shard known_size is still None each time. It also makes library.info's `bytes` (crates/engine/src/cmd/library/specs.rs:2024, size() on the window's thread over the control channel) list the whole folder on every call. This changes the library's own thumbs folder too, not only chosen ones. Fix: keep the partial sum for accounting (put/prune need a floor, not a fresh listing) and a separate "incomplete" flag that makes known_size/shown unknown and Discard's report honest; recount only on an explicit look or a later backoff. Test: count listings (or the hold hook) across several puts with one unlistable shard.
3. (Minor) The UI thread can wait on a folder through the UNMAKING lock. previews.rs:2463-2470: the removal thread holds UNMAKING while it runs unmake_folder_now (file system work on the made folder, maybe a sleeping share), and claim_unmaking (2444) holds it while it runs same_file (metadata) on every pending path. unmake_thumbs_folder pushes under the same lock (2456) and is called from thumbs_change_make on the window's thread (refused at make: prefs save failed, or another library opened while the check ran). Scenario: a change to a share folder fails to save and its removal hangs on the share; a second change that made its folder is refused at make; the window blocks until the share answers. Fix: never hold the list's lock during file system work (mark the entry "removing" under the lock, work outside it, and let a claim wait on a condvar off the UI thread), so the push never waits.
4. (Minor, test proves less than it says) crates/ui-egui/src/tests/thumbs_folder.rs (a_thumbnail_folder_status_request_looks_at_the_folder_on_a_worker) only checks that a task with "Thumbnail" in its label exists and that an answer comes; nothing holds the probe. A half-right fix that starts the task and also probes on the frame first passes. Hold the probe (as settings_draws_while_the_thumbnail_cache_in_use_is_counted_or_written does with its count hook) and assert frames return within the bound with no answer until it is let go.

Nits
- docs/whats-new.md (new sentence): Discard "waits for a move of thumbnails into the folder to end first" is not what the code does: it is refused (previews.rs thumbs_moving_in). Say "is refused while thumbnails are being moved into the folder".
- Open and the command disagree on the library's own thumbs spelled as an absolute path in prefs.json: the command maps it to the default (thumbs_change_check, same_file with default), open refuses it as "in the LightCraft library" (thumbs_refused via within(dir, lib_dir)). Only reachable by hand edit; map it to the default at open too, or say so.
- Each status-only control request spawns its own thread (thumbs_folder.rs status()); a script polling a hung share piles up threads. Reuse a running status task.
- The status reply has available: false for a refused folder but no reason field; a control-channel caller cannot tell refused from unplugged.

Regression pass (inputs whose result differs from main; whole diff)
- library.clearPreviews, library's own folder: failed removal, unlisted shard or cache folder, closed gate (#3240, library folder moved or renamed), gate closing midway: now an error with counts instead of a silent success. Intended by item 3. Missing own thumbs folder (fresh library): still success (NotFound is not unlisted). Retired cache / memory-only cache: success as before.
- library.clearPreviews while a Move job runs: refused (new job type, not on main). While a Delete job runs: allowed, as intended.
- DiskCache put/prune/size with an unlisted folder or entry: total no longer stored -> finding 2. With everything listed: unchanged.
- Opening a library: main never reads thumbsDir; absolute folder outside any library: used; inside this or another library: refused (but finding 1 when missing at open); relative: refused; the library folder itself (accepted by d3): refused, existing test changed accordingly.
- set_cache_mb / attach_thumb_cache with a refused folder: memory-only (new).
- Move/Delete of a refused folder in use: refused; existing omitted: Leave without probing (new).
- Low-disk check: a refused folder's drive not measured (new).
- Waited reply: built from the change's status; the non-wait reply unchanged in content.
- remove_all: a temp file in a shard of unknown identity is now a failure (counted in failed, not in progress).
- settle_thumbs_job: kept > 0 now forgets prepared sizes (move only).

Points of the brief: 1 settled (status on a worker; CLI/MCP in place); 2 settled for folders present at open, not for one missing at open (finding 1); 3 settled in what Discard says and the refusal during a move in, but its "unknown" total causes finding 2; 4 settled; 5 settled in logic, with finding 3 on the thread it can block; 6 settled; 7 settled (bounded polls; remaining fixed counts assert absence). Reply lines: true, except PRRT_kwDOU1ac_M7JORKE's test claim is weaker than said (finding 4), and the REVIEW line "a saved folder it refuses is ... never used" is not true for one missing at open (finding 1).

Outside reader's pass: UI-thread work (finding 3; library.info size(), finding 2; Discard on the window's thread for a chosen share is main's behaviour for the library folder, listed by the author); success after partial work (none found); value saved by one path and used unchecked by another (finding 1); reply from "now" (fixed); delayed cleanup acting on a reused folder (fixed); two background jobs on one folder (Discard vs Move: refused); fixed waits in tests (fixed).

Out-of-scope follow-ups (main does the same in code this PR does not change)
- Two app instances on one library: the last prefs.json writer wins for every setting, thumbsDir included (library.rs prefs save, line ~2023).

Checks run (RUST_TEST_THREADS=2, at 4dd6fde02)
- cargo test -p lightcraft-preview --lib: 64 passed (incl. one scratch test of mine, removed after).
- cargo test -p lightcraft-engine --lib -- thumb discarding clear disk_space missing preview_cache smart: 351 passed.
- cargo test -p lightcraft-ui-egui --lib -- thumbs_folder clear_preview settings_draws settings_says thumb_cache: 19 passed.
- Scratch tests (not committed): engine, chosen folder missing at open then back inside another library: FAILED as described (finding 1); preview, unlistable shard: known_size None after every put (finding 2).
- cargo fmt --check on preview, engine, ui-egui: clean. No CRLF in the diff; no other vendors' names in added lines.
Not run: clippy, the wasm check, reverted runs of the author's new tests, findings 3 and 4 by test (from reading), full suites, cargo xtask ci, Windows/macOS.
