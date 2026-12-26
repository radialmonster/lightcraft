Reviewed: acb6a127ad60e2558bc552c4fb91c0aad3f8885f
Verdict: NOT CLEAN

Scope: PR #6980 at claude/6980-d6, whole diff against merge base 47d9fef1 (11 commits), with the newest commit (acb6a127a: packet metadata read first, the look fitted before the packet's settings, "took effect" instead of "named a profile") read line by line.

Neighbour list (mine, made before reading the author's report)
- Records this import adds offline: one row; two or more rows that are untouched, edited, metadata-only (composing) or unreadable, in every order; camera named by the first row, by a later row, or only by the edited row's own packet.
- Packet forms: lc full settings (DevelopPatch::Full), crs partial, metadata-only, unreadable packet (merge_catalog_xmp Err before the fit runs), no packet.
- Settings text (Lua) on an edited row, on an untouched row (only untouched_crop), and settings text that cannot be read.
- Records the file step added online, duplicate-bytes records (start_from_file), library photos (library_row_start, updateExisting, keep_develop), and virtual copies of offline masters (copy_master_states).
- Other merge_into readers (Read Metadata from File, file import sidecar, Synchronize Folder), which now go through merge_metadata + merge_settings.
- keptOwnProfile report, Reset (import_look), sidecar_read_profile, edit time, undo (one batch op), MCP/CLI/web (same apply_prepared).
The author's list covers all of these except the three-row keptOwnProfile case below, which the author lists as a follow-up rather than as a regression against main.

Regression pass (inputs whose result differs from main)
1. Staged record, later row with an edit of its own (settings text or a develop packet): starts again from the start state, plus the import look when an earlier untouched row put it on. Main composed it onto the earlier rows. Intended by #6953.
2. Offline record whose packet names a camera (lc:scanCamera): the import look's profile is fitted to that camera, in Reset and in the settings while they still have the look's profile, for one row or several. Main did no fit. Intended (accepted in earlier reviews).
3. Edited row after an untouched row, packet profile rejected by the camera rule: falls back to the fitted look, and keptOwnProfile is counted. Main fell back to the unfitted look. Intended (the newest finding).
4. Edited row whose packet names the unfitted look's own restricted profile while the camera is known: now rejected (it no longer equals "own"). Intended; this is the camera rule a library photo gets.
5. Library photos (library_row_start): the condition moved into edits_of_its_own unchanged, with the same Target::for_photo(stored). No difference.
6. merge_into split: merge_metadata does not touch develop, and merge_settings sets sidecar_read_profile after the develop merge as before. No difference for the other readers.
7. merge_catalog_xmp `before`: for rows with looked=false (online, library, duplicate, copies) the callback only records the profile after merge_metadata, which is the profile before the call. No difference.
8. Three-row staged offline record where the edited middle row's packet profile is rejected and a later metadata row names another camera: keptOwnProfile drops from 1 (main) to absent. Not intended: Finding 1.

Findings
1. (Low; regression vs main in the import report) crates/engine/src/lightroom_catalog.rs:1183 (fit_offline_look, `*kept = picked.map_or(*kept, |picked| picked.kept) || fitted.profile != look.profile`), reached from the pre-read fit at :2069-2072 for a composing row with staged_fitted Some.
   Scenario: default raw preset with a profile made for camera S1. Row 1 is untouched and its packet names camera X2. Row 2 is edited, and its full-settings packet asks for a profile made for S3, which the camera rule rejects (keptOwnProfile is counted). Row 3 is metadata-only and its packet names S1. On the branch the report has no keptOwnProfile. On main (merge base) it has keptOwnProfile 1, with the same final settings and Reset profile (lut:offline-fallback-s1). I ran both: a scratch eprintln in the branch's own test (SCRATCH3ROW kept=None) and the same rows as a scratch test on the merge base (kept=Some(1), profile and Reset both lut:offline-fallback-s1). The record's settings are still row 2's edit, which asked for a profile the camera rule left out, so the count should stay. This is the half of thread PRRT_kwDOU1ac_M7JKvqv ("preserve a row's profile-rejection result") that is still open: the refit replaces what row 2 kept with what the fit kept. The author's report names it as a follow-up and not as a regression.
   Fix at the root: carry the rejection on the record. Add `rejected: bool` to Added and StagedRecord, set from the row's `merged.kept_own_profile` when its packet or settings text was the edit. A composing row ORs it into `kept` after its fit. A row whose develop state is its own (untouched or edited) resets it, like `fitted`. Add the S3 case's keptOwnProfile assertion to the last loop of a_rejected_profile_of_an_edited_offline_row_falls_back_to_a_fitted_look (tests.rs:5262-5275). It fails today.

Settled points (checked)
- The newest finding (CodeRabbit, 21:36): settled at the root. The fallback the sidecar merge gets is now the look fitted to the camera the record has once this packet's metadata is in. "Took effect" = named && !kept_own_profile, and for a Full patch that means the asked profile fits or equals the fitted own (presets.rs fit_profile/kept_own_profile). Partial packets come only from the crs mapping, which never yields a profile group, so carries_profile is false for them in practice. Harmless.
- PRRT_kwDOU1ac_M7JKvq0 (an edited row's chosen profile refitted by a later row): settled for packets, since took_profile clears from_look. For settings text the claim "maps no profile" is true: crs mapping has no profile paths, and at_text_defaults keeps the profile. So a text row never chooses one, and a refit of the look's profile under it is correct.
- PRRT_kwDOU1ac_M7JKvqv (kept cleared by the fit): the row's own rejection is now kept (still_kept with step_kept after the pre-fit). The three-row case is Finding 1.
- Unreadable packet: merge_catalog_xmp returns Err before the callback runs, so fitted_in_read stays false and the post fit runs. Correct.
- Tests: the new test asserts relations (fits, equals camera_defaults, contrast != 0), uses its own Session, and has no shared ids, so it is safe at RUST_TEST_THREADS=2. The author's three half-right variants are plausible. I did not re-run them.

Nits
- lightroom_catalog.rs:1747-1751: names_profile treats every Full patch as naming a profile. That is right for our own lc:settings, but the comment at :1779 could say so.

Out-of-scope follow-ups
- None beyond Finding 1.

Hygiene: no CRLF, no scratch files, no unrelated changes. New prose names no other product (only the XMP namespace URIs in test fixtures). Commit messages are clean.

Checks run
- cargo fmt --check -p lightcraft-engine on the head: ok.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings on the head: ok.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib -- lightroom_catalog presets sidecar on the head (plus one scratch eprintln line, removed afterwards): 428 passed, 0 failed, 1 ignored.
- Scratch test on the merge base for Finding 1: ran, keptOwnProfile 1. Not committed.
Checks not run
- wasm32 check: the target is not installed here.
- cargo xtask ci, other crates' tests, and the author's half-right variants.
- macOS/Windows: not run.
