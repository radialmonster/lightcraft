Reviewed: 5e24387f49bf0fb320099e6180b8be317dd9f006
Verdict: NOT CLEAN

Review of PR #6941 as a whole at claude/6941-d6, against merge base e8d58db2d. I read the two newest commits most closely: 48586995a (the frame_reads store rule) and 5e24387f4 (removes kept_tone_changed, rebuilds the fixture). Nobody had reviewed them.

Neighbour list (written before I read the author's report)
Everything that decides, carries or compares the decode's infrared choice or the starting colour:
- Choice and caches: source_ref_plain, origin_ref_of (preview builds), cached_source_stands_in, decoded_fits, source_facts, cache_source, infrared_fits, source_identity (render source_key and the held White Balance source key), frame_reads learns/stores (sources_with, Convert Negative scan workers), track_decode_change (undo, paste, presets).
- Fallbacks: the smart-preview fallback inside SourceRef::File and the non-raw infrared refusal.
- Web: the web store loader and render worker wire (both drop dcp).
- Import: AutoReader thumbnail and settings reads, negative_read, Copy as DNG Transfer.infrared, the legacy DNG probe (restores_dng).
- DNG writers: Export as DNG, Convert to DNG (neutral_dng_colour, plus reuse of an existing DNG through find_same_dng), Photo Merge tags (merge.rs:218).
- Colour and white balance: As Shot learning, LOOK_VERSION and RENDER_CACHE_VERSION.
The author's list covers all of these except Convert to DNG's reuse of an existing DNG (find_same_dng) and the web loaders. The web loaders are not a real scenario today (see nits).

Earlier points, checked at this head
- Thread PRRT_kwDOU1ac_M7JLUOa (store decision): settled. frame_reads requires the same decodes_infrared on both sides. Ordinary cases are unchanged: without a profile the new term equals uses_infrared, which learns already compares. With a profile that is not imported, both sides use uses_infrared.
- d5 review finding 1 (kept_tone_changed forgot measurements for a false reason): settled. kept_tone_changed and its test are gone, and track_decode_change is identical to main. I checked again that under a profile the choice reaches only kept_tone and SourceInfo.camera_tone, and that raw.color is restored (files/load.rs:138-152). Convert Negative measures only the image, so keeping the remembered failure is right.
- The rebuilt fixture now matches the decoder: same pixels, another camera_tone. With session.rs reverted to 4af42d2f7, the new store test fails at thumbnail_hash_tests.rs:457 (I ran it). A half-right fix that compares uses_infrared still fails it.
- Reply lines: the PRRT line and the REVIEW line are true at this head. The proposed PR-body sentence is accurate. Commit message 48586995a still says the choice "forgets" a measurement, which 5e24387f4 undoes (nit; it goes away on squash).
- Test-only wrappers (P1): cfg(test), and clippy is clean (see checks). Kept tone under a profile (P2): settled by decodes_infrared at every decode site, in source_identity and in infrared_fits.

Regression pass (inputs whose result differs from main)
- source_ref_plain, decoded_fits, cached_source_stands_in, source_facts, cache_source: differ only for a fitted-look raw with infrared stored under an imported profile (the choice is now passed in and compared). Intended. Proxy sources and photos without a profile are unchanged.
- SourceRef::File non-raw infrared refusal: now skipped under a profile. On main infrared was always false there, so the result is the same.
- source_identity: gains a key for fitted_look and infrared under any dcp: id, including a profile that is no longer imported, where the decode is the same either way. Effect: a needless re-decode, and the White Balance held source is released on toggle. Not wrong output. Follow-up below.
- frame_reads stores: differs only when the stored choice differs under the same imported profile. Intended.
- starting_colour_at: a black-and-white, not nearly black JPEG, no measured matrices, not infrared, not pre-balanced, and a named white now takes the typical camera. Intended. names_as_shot_white is the De Morgan form of the old as_shot_white_through check (NaN and zero included).
- Export, Convert and Copy as DNG colour: neutral for a stored infrared choice, typical otherwise. Intended.
- probe_legacy_dng: accepts either colour. Intended.
- Convert to DNG reuse (find_same_dng): an older neutral DNG no longer matches. Not intended: finding 1.
- auto_read and negative_read: decode_infrared matches decodes_infrared. A selected profile that is not imported behaves as on main.
- LOOK_VERSION 42 and RENDER_CACHE_VERSION 106: clash with #7013, a note only.

Findings
1. Low. crates/engine/src/cmd/convert.rs:94-96 (write_or_find_dng_for -> find_same_dng -> same_dng_image, convert.rs:170, which compares RawInfo.color): Convert to DNG no longer reuses a DNG converted before this change.
   Scenario: on main, a user runs Convert to DNG on shot.nef (a body without measured colour, grey camera JPEG, white balance recorded), then undoes it. Undo keeps shot.dng on disk, with neutral-fallback colour tags. After updating, the user converts again. The new encode carries the typical camera's tags, which differ (an_infrared_photos_dng_colour_is_not_a_typical_cameras asserts the forward matrices differ). So find_same_dng doesn't match, and a second file, shot-2.dng, is written beside the first. On main the first one would have been reused.
   The PR fixed the same thing for the import probe (job.rs:879-884, restores_dng accepts either colour) but not for Convert's reuse. Convert's help text promises that a DNG "that holds the same raw data and sensor/colour tags is reused".
   Fix: when a non-neutral encode finds no match, also look for a match against the neutral encode, as restores_dng does, and reuse that file. Add a test: write the neutral DNG next to the raw, convert, and assert that it is reused.

Nits
- apps/lightcraft-web/src/store.rs:151 and wire.rs:355-357 drop dcp but keep `infrared`. Under this PR, SourceRef::File can carry infrared=true with a profile. The web decode would then fit the infrared look instead of the plain decode. That is unreachable today, because the web can't import camera profiles: dcp_profiles reads from the file system. It would bite if that changes. Fix: send decodes_infrared(.., false) where dcp is dropped.
- import/job.rs restores_dng can run two full restore+encode+decode passes on a DNG that matches neither colour. This happens at import probe time only.
- Commit message 48586995a describes the forget that 5e24387f4 removes.

Out-of-scope follow-ups
- Needless re-decode under a profile with a tone curve, or one no longer imported: quick.rs:225 (source_identity) and cache.rs:702 (infrared_fits). Scenario: toggling Infrared on a photo under a DCP that has its own curve re-decodes the raw and releases the held White Balance source, though nothing in the decode changes.
- merge.rs:218 still uses starting_colour_tags (neutral false). On main, issue 6841 refuses merges of infrared photos.

Checks run (RUST_TEST_THREADS=2, at 5e24387f4)
- cargo test -p lightcraft-engine --lib with filters: infrared 19, camera_preview 172 (1 ignored), thumbnail_hash 29, negative 157, dng 100, convert::tests 19, import::job 9. All pass.
- cargo test -p lightcraft-raw --lib spectral: 9 pass.
- Revert check: session.rs at 4af42d2f7 makes a_read_with_another_infrared_choice_under_the_profile_leaves_the_photos_cached_decode fail at :457.
- cargo fmt --check (engine, raw): clean. git diff --check: clean. No CRLF. No other vendors' product names in the added lines.
- cargo clippy -p lightcraft-engine -p lightcraft-raw --lib --tests -- -D warnings: clean.
Not run: the full engine lib suite, engine integration tests, ui-egui, mcp, web crate tests, the wasm check, cargo xtask ci, or any real-raw corpus render. I did not run a test for finding 1; it rests on reading the code plus the existing colour-tag test.
