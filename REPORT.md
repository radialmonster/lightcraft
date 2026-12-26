Branch claude/6941-d6, head 5e24387f4, base 48586995a (claude/6941-d5); one commit, no merge of main.

Root cause (review finding 1)
I read the decoder to check the premise. Under an imported camera profile, with.infrared reaches only kept_tone (files/load.rs:138-152, starting_colour_at_file_gain), and from there only SourceInfo.camera_tone (load.rs:262). The fit changes nothing but raw.color (camera.fill in colour.rs starting_colour_at), and load.rs:148 restores it. The image is built from the second fit, which gets `with.infrared && dcp.is_none()` (load.rs:173). That is false on both sides, so the pixels are identical. Convert Negative measures only the image, so a remembered failed measurement still holds after the choice changes. kept_tone_changed forgot those measurements for a false reason.

Neighbour list
- lib.rs track_decode_change: changed. kept_tone_changed is removed, and the function is back to its 4af42d2f7 form.
- session.rs frame_reads stores: covered, kept. camera_tone differs, so storing that read over the photo's cached decode still loses the cached decode.
- thumbnail_hash_tests.rs infrared_photo_under_a_profile fixture: changed. It now returns the same pixels on both sides and another camera_tone when the decode knows the choice under the profile, as the decoder does. Its doc says so.
- cmd/negative.rs measure and cache.rs unmeasurable: not affected. They key on image hash or image, which don't change.
- infrared_fits, source_identity: not affected. They are untouched, and a different camera_tone still needs its own cache entry.

What changed
- Removed kept_tone_changed (lib.rs) and its test, changing_the_infrared_choice_under_the_profile_forgets_a_failed_measurement.
- Fixture: same pixels [0.2; 3]. A CameraTone with twice the lift when with.infrared && with.dcp is set, a plainer one otherwise.
- The store test now asserts the same pixels, a different camera_tone, and that the photo's cached decode still stands in.
- Nits: the spectral.rs typical() doc now cites the engine's camera_preview::starting_colour_for_photo, and its paragraph is rewrapped. The long line in the colour.rs starting_colour_at comment is rewrapped. The fixture doc is corrected.

Tests
- a_read_with_another_infrared_choice_under_the_profile_leaves_the_photos_cached_decode: fails with session.rs reverted to 4af42d2f7, at thumbnail_hash_tests.rs:457, the cached-decode assertion. With the fixture's tone the same on both sides, the "another kept tone" assertion catches it, so the fixture can't quietly stop modelling the difference.

Checks run (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-engine --lib with filters: thumbnail_hash 29 passed, infrared 19 passed, camera_preview 172 passed (1 ignored), negative 157 passed. Each count is one fewer where the removed test was counted.
- cargo test -p lightcraft-raw --lib spectral: 9 passed.
- cargo fmt --check (engine, raw) and git diff --check: clean.
- cargo clippy -p lightcraft-engine -p lightcraft-raw --lib --tests -- -D warnings: clean.
- cargo check -p lightcraft-engine --target wasm32-unknown-unknown: builds. Its warnings are all in files this commit doesn't touch.
Not run: the full engine lib suite, integration tests, ui-egui, mcp, cargo xtask ci, or any real-raw render.

Follow-ups (unchanged)
- Needless re-decode when the profile has its own tone curve (quick.rs:225, cache.rs:702, session.rs:1143).
- merge.rs:218 still uses starting_colour_tags.

PRRT_kwDOU1ac_M7JLUOa: Correction: under a profile the stored choice doesn't change the decoded pixels, only the kept tone the source reports (camera_tone). So the fix is the store rule alone (frame_reads no longer lets such a read replace the cached decode), and failed negative measurements are no longer forgotten when the choice changes, since the pixels they measured are the same.
REVIEW: Finding 1 is fixed: kept_tone_changed and its test are removed, frame_reads is kept, and the fixture now gives the same pixels and another camera_tone, like the decoder. The nits in spectral.rs, colour.rs and the fixture are fixed.

PR body. Replace this sentence:
"A read with settings whose stored choice differs, such as a preset's preview, doesn't replace the photo's cached decode, and changing the choice under a profile clears a failed negative measurement as a profile change does."
with:
"Under a profile the choice changes only the tone the source reports, not its pixels, so a read with settings whose stored choice differs, such as a preset's preview, doesn't replace the photo's cached decode."
