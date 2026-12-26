# 6941-d5

Branch claude/6941-d5, head 48586995a, base 4af42d2f7fb20c2b5686c8fcce7aa1b09a071ca6 (the fork's fix/issue-2307). One commit, no merge of main.

Root cause
Session::frame_reads (crates/engine/src/media/session.rs:1139) decided whether a read made with other develop settings may replace the photo's cached source by comparing uses_infrared, which is false on both sides under an imported camera profile. But since this PR the decode under a profile is given the stored choice (decodes_infrared) and fits a different kept tone with it. A preset preview or other read that flips the stored choice therefore stored its decode over the photo's own; the next read rejected it in infrared_fits and decoded again. Pixels stayed right; the cached decode (and the offline fallback it gives) was lost.
Same mistake, second place: Session::track_decode_change (crates/engine/src/lib.rs:1582) treats a camera-profile or hot-pixel change as a raw decode change (forgets failed negative measurements), but a change of the stored choice under a profile, which changes the decoded pixels the same way, was not counted.

What changed
- session.rs frame_reads: stores additionally requires decodes_infrared(p, current settings, current profile present) == decodes_infrared(q, requested settings, requested profile present). learns is unchanged.
- lib.rs track_decode_change: kept_tone_changed (same comparison, profile presence from camera_profile_of / camera_profile_named) joins raw_changed, so measurements are forgotten as for a profile change.
Every other uses_infrared comparison was checked and settled as correct:
- session.rs:1138 learns: under the same profile the stored choice changes only the kept tone, not the as-shot white the decode reports, so learning stays allowed.
- session.rs:614 (embedded_of) and :757 (quick_thumb_job): they ask whether the camera JPEG can stand for an unedited raw; that depends on the infrared look, not on a profile's kept tone (the JPEG never shows the profile).
- lib.rs:1582 invalidation itself: right for the look (it also picks another smart preview); the kept-tone change needs no full forget because cached sources are told apart by infrared_fits, like sources of another profile.
- media/cache.rs:653 origin_ref_of: builds a decode with no camera profile, where decodes_infrared(.., false) is uses_infrared.
- smart.rs:67, export/prepare.rs:416, aidefringe.rs:514, cmd/convert.rs:334: the infrared look's smart-preview identity and refusals, correctly on uses_infrared.

Tests (crates/engine/src/media/thumbnail_hash_tests.rs, RUST_TEST_THREADS=2)
- a_read_with_another_infrared_choice_under_the_profile_leaves_the_photos_cached_decode: through Session::sources_with, the photo's own read, then a read with the choice off; the photo's cached decode still stands in. Fails with the fix reverted (line 452).
- changing_the_infrared_choice_under_the_profile_forgets_a_failed_measurement: Session::commit of SetDevelop turning the choice off forgets a remembered failed measurement. Fails with the fix reverted (line 469).

Checks run
- cargo fmt -p lightcraft-engine -- --check: clean. git diff --check: clean.
- cargo test -p lightcraft-engine --lib: 4131 passed, 0 failed, 12 ignored.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: clean.
- cargo check -p lightcraft-engine --target wasm32-unknown-unknown: clean.
Not run: cargo xtask ci, engine integration tests, ui-egui and mcp suites, lightcraft-raw (not touched).

Replies
- PRRT_kwDOU1ac_M7JLUOa: Fixed. frame_reads now stores a read only when its decode's infrared choice (decodes_infrared, with or without the profile on each side) matches the photo's, so a preset preview that flips the stored choice under a profile still reads the file but no longer replaces the cached source; learns is unchanged. The same comparison now makes a change of the choice under a profile forget failed negative measurements, as a profile change does (lib.rs track_decode_change). Tested through sources_with and commit.
- REVIEW: The remaining uses_infrared comparisons were checked: learns (session.rs:1138), the camera-JPEG thumbnail paths (session.rs:614, :757), the look invalidation (lib.rs:1582), origin_ref_of (cache.rs:653) and the refusals ask about the infrared look itself and stay; only the store decision and the measurement reset needed the decode's choice.

PR body: add this sentence after "...and the choice is part of the source's cache identity.":
A read with settings whose stored choice differs, such as a preset's preview, doesn't replace the photo's cached decode, and changing the choice under a profile clears a failed negative measurement as a profile change does.

Follow-ups (not in this change)
- crates/engine/src/media/session.rs:1139: stores does not compare the chosen lens profile (chosen_lens) either, so a read with another chosen lens could replace the cached source; same pattern, outside this PR.
- crates/engine/src/merge.rs:218 still uses starting_colour_tags (noted before).
