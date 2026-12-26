Reviewed: 48586995a59967121a14d4b95a4d73c49510022b
Verdict: NOT CLEAN

Review of PR #6941 as a whole at claude/6941-d5 against merge base e8d58db2d. Most care on 48586995a (the answer to thread PRRT_kwDOU1ac_M7JLUOa), which nobody had reviewed.

My neighbour list (made before reading the author's report)
Everything that decides or compares the decode's infrared choice: source_ref_plain, infrared_fits (cached_source_stands_in, decoded_fits, source_facts), cache_source for render results, source_identity (which is also in the WB loader's key), frame_reads learns/stores (sources_with, and the Convert Negative scan workers in cmd/negative.rs), track_decode_change (invalidate / forget measurements, undo, paste, presets through SetDevelop), origin_ref_of (preview builds, web worker wire), the smart-preview fallback inside SourceRef::File, the import AutoReader and ScanReader, Copy/Export/Convert as DNG, the legacy DNG check, Photo Merge (merge.rs:218), and a profile that is no longer imported.
The author's list covers the same paths. Nothing is missing from it.

Earlier review points, checked at this head
- Test-only wrappers (wanikhawar P1, autocraft 1): settled. starting_colour, with_starting_colour and starting_colour_tags_with_correction are cfg(test). starting_colour_tags is still used in production (merge.rs:218). clippy -D warnings is clean.
- Kept tone under a profile gets false (wanikhawar P2, autocraft 2): settled at the root by decodes_infrared, at every decode site, in the cache identity and in infrared_fits.
- Thread 508 store decision: settled. frame_reads now requires the same decodes_infrared on both sides. learns can stay as it is: under the profile, xy and the transform come from starting_colour_for_photo with `infrared && dcp.is_none()`, which is false on both sides (load.rs:172), so the as-shot white the read reports doesn't change. For photos without a profile the new term equals uses_infrared, which learns already compares, so ordinary cases are unchanged.

Findings
1. Low. lib.rs:1591-1594: kept_tone_changed forgets failed negative measurements because of a premise that is false. The reply line and commit message are not accurate.
   The commit and the reply say that changing the stored choice under a profile "changes the decoded pixels, as a profile change gives". It doesn't. With a profile, with.infrared reaches only `kept_tone` (load.rs:138-152). That value goes only into SourceInfo.camera_tone (load.rs:262), and raw.color is restored after the fit (`raw.color = own`). The image is built from the same raw.color, xy and transform either way (load.rs:175-235). Convert Negative measures only source.image (cmd/negative.rs:665 -> pipeline::negative::measure), and failed scans are matched by image hash or by the image itself (cache.rs:299-344). The remembered failure therefore still holds for the new choice.
   Scenario: a raw with a curve-less imported camera profile and Infrared stored, on which Convert Negative failed (flat scan). The user turns Infrared off. The failure is forgotten, and the next conversion decodes and measures the same pixels again and fails again. The cost is wasted work, not wrong output.
   The test changing_the_infrared_choice_under_the_profile_forgets_a_failed_measurement (thumbnail_hash_tests.rs:458) only passes because the shared fixture's file_loader returns brighter pixels when `with.infrared && with.dcp.is_some()` (thumbnail_hash_tests.rs:432-434). The real decoder never does that. The test locks in a behaviour the product doesn't need.
   Fix: drop kept_tone_changed and that test. Keep the frame_reads change: SourceInfo.camera_tone differs, so storing that read over the photo's cache was a real problem. Correct the reply and the proposed PR-body sentence, so they claim the store fix only. Alternatively, keep the forget but justify it truthfully. As written, the stated reason is wrong.

Nits (not blocking)
- spectral.rs typical() doc cites `camera_preview::starting_colour`, which is now test-only. The production path is starting_colour_for_photo / starting_colour_at.
- colour.rs: one line of the new comment in starting_colour_at ("unit multipliers: Sony's M and S size ARWs ... they keep the fallback, and") runs far past the width of the rest of the comment.
- The infrared_photo_under_a_profile fixture's doc says decodes "give brighter pixels when they know the choice". That is a stand-in for a different camera_tone, so the doc should say so (see finding 1).
- import/job.rs restores_dng does up to two full restore+encode+decode passes for a legacy DNG that matches neither colour. This happens only at import probe time.

Out-of-scope follow-ups
- Needless re-decode under a profile with a tone curve. quick.rs:225 (source_identity), cache.rs:702 (infrared_fits) and the new session.rs:1143 treat the stored choice under any imported profile as a different decode. But the kept tone is used only when the profile has no tone curve and the file has no DNG tone curve (load.rs:138-139). Scenario: a photo under a DCP that has its own curve. Toggling Infrared re-decodes the raw, and a preset preview that flips the choice is not cached, although nothing in the decode changes. This is cheap to fix if the choice is folded in only where kept_tone can apply. It needs per-profile knowledge, which the identity doesn't have today.
- merge.rs:218 still uses starting_colour_tags (neutral false). The author already notes this.

Tests vs half-right fixes
I reverted lib.rs and session.rs to 4af42d2f7 and kept the new tests. Both fail: thumbnail_hash_tests.rs:452 and :469. The store test asserts a relation: the cached decode still stands in after the other read. It has no shared ids or globals: each test builds its own Session.

Checks run
- cargo test -p lightcraft-engine --lib, filters infrared (20), camera_preview (172, 1 ignored), thumbnail_hash (30), negative (157), RUST_TEST_THREADS=2: all pass.
- Revert check of the two new tests: both fail without the fix.
- cargo test -p lightcraft-raw --lib spectral: 9 pass.
- cargo fmt --check (engine, raw): clean. git diff --check: clean. No CRLF.
- cargo clippy -p lightcraft-engine -p lightcraft-raw --lib --tests -- -D warnings: clean.
- cargo check -p lightcraft-engine --target wasm32-unknown-unknown: builds. Its 4 warnings are all in files this PR doesn't touch.
Not run: the full engine lib suite, engine integration tests, ui-egui, mcp, cargo xtask ci, or any real-raw corpus render.
