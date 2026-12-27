# PR #6935, step d4 (thumbnail cache folder, issue #903)

Branch: claude/6935-d4
Base: claude/6935-d3 43913c25ec7bcc9f4b161855eaa41b4f6e38e4cf (merge base with upstream main: cc863a3bb, no merge of main)
Head: 4dd6fde0225f7a8ea49b44ed37a6b528a0d0b8b2 (one commit on the base)

## Root causes
1. Status-only library.thumbnailCacheLocation over the control channel: thumbs_folder::ask returned None for a
   request without path/reset, so the dispatcher ran the command on the UI frame, and thumbs_location_json looked at
   the folder (is_dir, a listing up to the first thumbnail) there.
2. Opening a library: the rule a chosen folder must meet lived only inside the command's check
   (thumbs_change_check). Opening used only "absolute" as its gate (library open, attach_thumb_cache,
   set_cache_mb), so a prefs.json naming another library's thumbs folder, or a folder inside its own library,
   attached a writable cache there. Deeper: the session had no state for "the saved folder is refused", so every
   later path that (re)attaches the cache (a cache size change) took it into use again, the move/discard of the
   "folder in use" could act on it, and choosing the same path again hit the "same folder" shortcut, which ran
   before the rule.
3. Discard Preview Cache: DiskCache::clear answered a bool that was true for anything but a missing chosen folder.
   Its listing (scan) dropped "could not list" reports, removal errors were ignored, a closed gate returned true, and
   the total was then stored as 0. Separately, nothing coordinated the discard with a running Move job, which writes
   files into the folder directly (not through the cache's generation).
4. Waited reply: thumbs_change_ended built the reply from thumbs_status_job(current session), so a library opened
   while the move ran supplied path/default/custom.
5. Delayed cleanup: unmake_thumbs_folder spawned a removal keyed by nothing; a retry's check saw the folder exist
   (made = false) and took it into use, then the stale removal took its tag and, if empty, the folder.
6. settle_thumbs_job counted a move with kept > 0 and no failure as complete; remove_all skipped a temp file in a
   shard of unknown identity without recording anything.
7. The waited-move UI test stepped a fixed 40 frames and then asserted the change was applied.

## Neighbour list
Rule for a chosen folder (thumbs_refused, new, one function):
- library.thumbnailCacheLocation check (path given): changed, uses it, now before the "same folder" shortcut.
- Library open (open_stores): changed, computes Session::thumbs_refused with it; a refused folder is reported
  (ThumbnailFolder warning, heading "Thumbnail cache folder not available", text with the reason) and not attached.
- Session::attach_thumb_cache (after a change), set_cache_mb (attaches when absent): changed, both skip a refused
  folder (and still a relative one).
- thumbs_status_job probe (Settings In use row, control-channel status, CLI/MCP): changed, a refused folder is
  available: false, thumbnails: false (so Settings asks nothing about its thumbnails).
- Move/Delete of the folder in use (check): changed, refused for a refused folder as for a relative one; with no
  `existing`, Leave without probing it.
- Low-disk check (disk_space.rs): changed, a refused folder's drive is not measured.
- Reset (Use Library Folder): not affected by the rule (the library's own thumbs); works from a refused folder,
  leaving its files.
- Web: not affected (no library on disk, no chosen folder); thumbs_refused now compiles on every target.
- prefs.json: not affected, the saved value is kept as the person wrote it until a change replaces it.
Clear and its report (DiskCache::clear -> Cleared, PreviewCache::clear -> Cleared):
- listed() (used by put, prune, size, clear): changed, counts unlisted folders/entries (the cache folder itself too).
- put/prune/size: changed only in what they store: a listing that missed anything is not stored as the total.
- clear: changed, reports removed/failed/unlisted/stopped (gate closed before or midway, folder gone); total stored
  only when complete.
- library.clearPreviews (File > Discard Preview Cache, Settings Clear Cache, CLI, MCP, control channel): changed,
  refused while a Move job runs into the folder (nothing discarded, says what to do); otherwise clears memory and
  says what it could not delete or list, with counts. The app's toast for this command's error is unchanged code.
- Web wire cache.clear(): not affected (ignores the answer; memory-only there).
- Engine/ui tests calling clear() as a statement: not affected.
- take_over_old (scan_until), stats/any/thumbnails, move_all: not affected (do not go through listed()).
Waited reply: thumbs_change_ended (window control channel), thumbs_change_apply (CLI/MCP, same thread): changed,
both use the status taken when the change was made; the background (non-wait) reply too, unchanged in content.
Pending cleanup: unmake_thumbs_folder (both refusal points in thumbs_change_make): changed; the check's "made"
claims a pending folder (same path or same_file); unmake_folder_now in the check (synchronous): not affected.
Kept/temp: settle_thumbs_job: changed; remove_all: changed; move_all: not affected (moves thumbnails only, temp
files are not listed for it).
Status on a worker: thumbs_folder::ask (control channel): changed. Settings already probes on a worker (checked:
performance.rs thumbs_location/refresh_thumbs_probe). CLI and MCP run in place, as intended.
Other UI-frame paths that touch a folder, checked: library.info `bytes` (d.size()) and the GUI's Discard Preview
Cache list/delete on the window's thread; both predate this PR for the library's own folder (follow-ups).
Undo/redo: none of these commands are undoable. Library switch midway: covered (reply, job stop on open, discard
refusal is per session). Stopped part way: the move job's stop/gate is unchanged; a discard stopped by the gate says so.

## Answers to the brief
1. Fixed: a status-only request from the control channel is answered by a task ("Thumbnail Cache Status") whose
   worker runs the probe; the status part is built on the frame without file system work.
2. Fixed with one rule (thumbs_refused) for the command and for opening. It looks only at paths and the folders
   above the chosen one (canonicalize, whether each is a library): no listing, no probe file, the same drive the
   existing is_dir already touched. What the person sees: the existing "Thumbnail cache folder not available" notice
   with the true reason, Settings' In use row "folder not available", Use Library Folder available (no question
   about the thumbnails there, they are left).
   A folder in use that main or an earlier head allowed: main had no such setting, so main users are not affected.
   A folder saved by an earlier head of this PR that the rule now refuses (the library folder itself or a folder in
   it, e.g. one edited into prefs.json, which d3 accepted and used) is, from this version on, reported when the
   library opens and not used; thumbnails are kept in memory; its files stay where they are and are never moved or
   deleted by the app; Use Library Folder goes back to `thumbs` in the library. The existing test that relied on
   the old behaviour (use_library_folder_works_from_a_folder_that_holds_the_library, the hand-edited library
   folder part) now checks this.
3. Fixed: success only when every cache file was listed and removed and nothing stopped it; otherwise an error
   with counts (files deleted, could not be deleted, folders/files not listed, why it stopped), and the size is
   unknown (counted again), not 0. A closed write gate (before or midway) is reported for every folder.
   Discard during a Move into the folder: refused with a clear message. Chosen over stopping the move because a
   stop only takes effect between files (a file in flight could still land after the clear) and would end the
   person's earlier request without telling them; refusing keeps both wishes and tells them what to do. A Delete of
   the old folder is no reason to refuse: it never writes into the folder in use.
4. Fixed: the waited reply is the status taken when the change was made, plus the job's own result.
5. Fixed: pending removals are listed; the check claims a pending folder (same path or same identity) before using
   it, under the list's lock (a removal in progress finishes first), and then owns it as made.
6. Fixed: kept > 0 makes a move incomplete (prepared records forgotten); a temp file left in a shard of unknown
   identity is a failure with the reason, not counted as a thumbnail or in progress.
7. Fixed: bounded poll for the folder change; the Settings test's fixed 3 frames before the probe started are now
   a bounded poll too. The remaining fixed frame counts assert that nothing happens (frames return, no answer).

## Tests (RUST_TEST_THREADS=2) and which fail without the change
New, each failed with its fix reverted (engine five in one build with all five reverted; preview and UI likewise):
- preview a_clear_that_could_not_list_or_remove_everything_says_so: FAILED with the listing ignoring unlisted
  entries; FAILED (separately) with failed removals not counted.
- preview a_chosen_folder_gone_while_it_is_cleared_is_not_cleared (d3-review nit 1): FAILED without the end check.
- preview a_temp_file_left_in_a_shard_of_unknown_identity_is_a_failure: FAILED with the temp file not reported.
- preview a_closed_gate_keeps_the_cache_from_changing_its_folder, a_gate_that_closes_during_a_prune_or_a_clear_stops_it
  (extended): FAILED with a closed gate not reported.
- engine thumbnail_folders_the_command_refuses_are_not_used_when_a_library_opens: FAILED without the open rule.
- engine discarding_previews_while_thumbnails_move_in_is_refused: FAILED without the refusal.
- engine a_waited_thumbnail_move_is_answered_for_its_own_library: FAILED (path of the other library).
- engine a_retried_thumbnail_folder_is_not_removed_by_the_cleanup_of_the_failed_change: FAILED without the claim.
- engine a_thumbnail_move_that_kept_a_shared_shard_forgets_what_was_prepared (unix): FAILED without kept.
- ui-egui tests::thumbs_folder::a_thumbnail_folder_status_request_looks_at_the_folder_on_a_worker: FAILED with
  ask() returning None again.
Changed: use_library_folder_works_from_a_folder_that_holds_the_library (see 2); the two UI tests' fixed counts (7).
Half-right versions tried:
- Opening checks the rule, but a cache size change still attaches the folder (set_cache_mb gated on "absolute"
  only): the open-rule test FAILED ("a change of the size does not take it into use").
- The rule checked after the "same folder" shortcut: FAILED (choosing the refused folder again was accepted).
- Move/Delete refused only for a relative folder in use, not a refused one: FAILED (it moved the other
  library's thumbnail).
- Discard: a closed gate (before or midway) not reported: two preview gate tests FAILED; failed removals not counted:
  the partial-clear test FAILED.
- Not tried: a claim by path equality only (the test uses one spelling; same_file covers a second spelling);
  put() storing a partial total (only prune and size are asserted).

## After reading my own diff (changed conditions, inputs that now differ from main)
- DiskCache put/prune/size: differ from main only when a folder or entry can't be listed: the total is then not
  stored (counted again next time) instead of a short total. Applies to the library's own folder too; harmless.
- DiskCache::clear / library.clearPreviews: differ from main when a removal fails, a shard or the folder can't be
  listed, or the gate is closed (#3240), for the library's own folder too: an error with counts instead of "✓".
  Asked for by item 3 and the review (AGENTS rule 15); the previews in memory are discarded as before.
- library.clearPreviews while a Move job runs: refused (new job type, not on main).
- Opening a library: main never read thumbsDir. Ordinary cases checked: an absolute folder outside any library
  (used, unchanged), a folder that holds the library (allowed, existing test), a missing chosen folder (warning, as
  before), the library's own thumbs named another way through the command (still the default).
Outside-reviewer pass, checked: work on the UI thread (status fixed; open does path-only work; follow-ups below),
success after partial work (clear fixed; move kept/failed shown in Settings), state from "now" (waited reply fixed;
thumbs_moving_in reads the folder in use, which can't change while the job runs), a delayed job acting on a reused
folder (cleanup fixed; retire_later retires an object, not a path), fixed waits in tests (fixed).

## Checks
Run (final state unless said):
- cargo test -p lightcraft-preview --lib: 63 passed.
- cargo test -p lightcraft-engine --lib -- thumb discarding clear disk_space missing preview_cache smart: 351 passed.
- cargo test -p lightcraft-ui-egui --lib -- thumbs_folder clear_preview settings_draws settings_says thumb_cache:
  19 passed (run before the last change, which only spelled out std::path types in four engine signatures for wasm;
  the engine tests above were rerun after it).
- Reverted runs as listed under Tests (each new test failed).
- cargo fmt --check on the three crates: clean. git diff --check: clean.
- cargo clippy -p lightcraft-preview -p lightcraft-engine -p lightcraft-ui-egui --all-targets -- -D warnings: only
  the 20 known drop_non_drop errors in untouched ui-egui test files (widgets/tests_text_button.rs,
  icon_button_tests.rs, date_picker/interaction_tests.rs, history_sdk_action_tests.rs,
  point_color_controls_tests.rs), as on the base; nothing in preview or engine. Run before the wasm path fix.
- cargo check --target wasm32-unknown-unknown on the three crates: passes (it first caught missing Path imports on
  wasm, fixed); warnings 1 / 4 / 13, the same counts as the base.
Not run: the full engine and ui-egui suites, cargo xtask ci, the app by hand, Windows and macOS.

## Follow-ups (not this PR's code, or out of scope)
- crates/engine/src/cmd/library/specs.rs library.info: `bytes` calls DiskCache::size() on the command's thread,
  which over the control channel is the window's; a chosen folder on a sleeping share holds a frame (same for the
  library's own folder on a share, on main).
- library.clearPreviews from the menu runs on the window's thread and lists/deletes there (main's behaviour for the
  library's own folder).
- Opening a library retires the previous cache on the opening thread (main's attach_disk_cache does the same).
- A chosen folder that is missing when the library opens is checked by the rule only on paths that exist then; a
  drive that comes back with that path inside a library is not re-checked until the next open.
- Carried: prune overwrites a concurrent write's accounting; get's dropped entry is not taken off the total;
  library.smartPreviewsLocation changes folders on the window's thread; folder_id on Windows by canonical path.

## Thread replies (final state)
PRRT_kwDOU1ac_M7JORJ8: Fixed: a move that kept thumbnails in a shard shared with the new folder now counts as incomplete, so what was prepared is forgotten and prepared again; shared shards are still left untouched. A test moves with one linked shard and checks it.
PRRT_kwDOU1ac_M7JORJ-: Fixed: a folder made for a refused change is listed as pending removal, and a later change that takes the same folder (same path or same identity) claims it first, under the list's lock, so the removal skips it; the claiming change then owns it and takes it away if it is refused too. A test holds the removal until after the retry and checks the folder and its tag stay.
PRRT_kwDOU1ac_M7JORKA: Fixed: a temp file left because its shard's identity can't be read is recorded as a failure with the reason; it is not counted as a thumbnail or in the progress. Test added.
PRRT_kwDOU1ac_M7JORKE: Fixed: a status-only request from the control channel is answered by a task whose worker looks at the folder; the frame builds only the status without file system work. CLI and MCP run in place. Test checks it is answered later, by the task.
PRRT_kwDOU1ac_M7JORKI: Fixed: the test now waits for the folder change with a bounded poll (each frame within 5 s, no answer meanwhile); the Settings test's fixed frame count before the probe started is a bounded poll too.
REVIEW: Opening a library now applies the same rule as the command (absolute, not in any library's folder), and a saved folder it refuses is reported with why and never used, not even by a cache size change; its files are never moved or deleted, and Use Library Folder works from there. Discard Preview Cache reports success only when every cache file was listed and removed; otherwise it says how many files it deleted, could not delete or could not list, and why it stopped, and the cache's size is counted again rather than set to 0. While thumbnails are being moved into the folder, Discard is refused with what to do (a stop would only take effect between files and would end the earlier request silently). A waited reply is built from the change's own status, never from the library open when the move ends.

## PR body sentences (replace the earlier ones that they contradict)
"The rule a chosen folder must meet (an absolute path, not inside any library's folder) is checked when the folder
is chosen and again when a library opens with it: a folder saved in the library that the rule refuses (edited into
prefs.json, copied from another library, or saved by an earlier test build) is reported with the reason and not
used; thumbnails stay in memory, nothing in that folder is written, moved or deleted, and Use Library Folder goes
back to the library's own folder."

"Discard Preview Cache reports success only when every file of the cache was listed and deleted. Otherwise it says
how many files it deleted, how many it could not delete, how many folders or files it could not list, and why it
stopped (a missing folder, or a library folder that is not the one it was opened from), and the cache's size is
counted again instead of being set to zero. It is refused, with what to do, while thumbnails are being moved into
the folder."

"A request over the app's control channel that only asks where the folder is looks at it on a worker too. A change
asked to wait is answered with the folders of that change, even if another library was opened meanwhile."

Remove: "a folder that is there but can't be listed counts as empty" (no longer true: it is reported, and never
counted as empty).
