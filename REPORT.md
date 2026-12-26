# 6941-d1

Branch claude/6941-d1, head f2381a6dcc3f09d53beddf38f170b6093382b584, base 5e574c595503452a5d885573683550dc3e0b64f4 (PR #6941 head). One commit.

Root causes and changes
1. Test-only wrappers. After c1/c2, starting_colour and starting_colour_tags_with_correction had callers only in tests; cargo clippy -p lightcraft-engine --lib -- -D warnings (no --tests) failed with two dead_code errors (seen before the change). Both are now #[cfg(test)]; the doc moved to starting_colour_tags_at. The same command now passes.
2. Infrared under an imported profile. media::uses_infrared is false whenever a dcp: profile is selected, and every source/decode entry fed it to RawDecode.infrared, so files::load's kept-tone fit (starting_colour_at_file_gain(.., with.infrared)) always ran as non-infrared under a profile. New media::decodes_infrared(p, settings, profile): with the profile in the decode, the stored choice (fitted look && settings.infrared); without it, uses_infrared as before (a selected profile that is no longer imported still decodes without the infrared look). Used by MediaCache::source_ref_plain, the negative scan read and the import Auto read (AutoReader::decode_infrared, in ask and ask_look). quick::source_identity adds "infrared-kept-tone" only when the stored choice is on under a dcp id (other keys unchanged; decoder, render and smart-preview keys untouched). One matcher, cache::infrared_fits, used by source_facts, decoded_fits, cached_source_stands_in and Session::cache_source (smart-preview sources still compare against the infrared look). The "infrared requires RAW" refusal applies only without a profile. load.rs already used with.infrared && dcp.is_none() for the look, so the loader is unchanged.
3. Sony M/S ARWs. craft-raw at ef61dfc (arw.rs, the RawImage built near line 837) delivers linear YCbCr ARWs as cpp 3, no CFA, wb_multipliers Some([1;3]), with the real multipliers in balanced_with; lightcraft-raw's convert::color drops balanced_with. New lightcraft_raw::samples_carry_white_balance(raw) (ARW, cpp 3, no CFA, unit multipliers) mirrors that mark; the typical camera is not used for such raws, so they keep the neutral fallback and their As Shot. The shared test fixture grey_jpeg_raw had exactly that signature; it is now a NEF with multipliers [2,1,1.5] (new jpeg_raw helper).
4. Nearly black JPEG. monochrome() passes a nearly black colour JPEG (channels within 0.002). The PR's own docs and What's New say colour JPEGs and dark/pushed frames keep the fallback, so the code now follows them: fit_preview returns mono::Grey { black_and_white, nearly_black } and the typical camera needs black_and_white && !nearly_black. nearly_black is the near-black tone fallback's existing rule (9 in 10 pixels below luminance 0.015), now one function used by both. The #577 black-and-white tone fit is unchanged. I could not read the PR body (this session has no API access to storytold/lightcraft); the docs now name nearly black JPEGs and M/S raws explicitly, and the body text below says the same, so code and body agree once it is added.

Tests (all pass, RUST_TEST_THREADS=2)
- media::thumbnail_hash_tests::the_stored_infrared_choice_reaches_a_decode_under_an_imported_camera_profile: under a loaded dcp the render job's source carries infrared, the loader sees it with the profile, source_identity differs with the choice off, a cached source without it does not stand in and one with it does, a missing profile decodes with neither. Run reverted: fails without the cache.rs change ("the stored choice is given to the decode") and without the source_identity change ("in the source cache key").
- camera_preview::tests::raws_whose_samples_carry_the_white_balance_keep_the_fallback_and_their_as_shot: a synthetic probe shaped as the decoder delivers an M/S ARW, through starting_colour_for_photo: fallback, no matrices, same As Shot xy, tone still fitted; the same file with real multipliers takes the typical camera. Fails reverted (run).
- camera_preview::tests::a_nearly_black_jpeg_keeps_the_fallback: a real JPEG through look_proxies (Grey::of: grey and nearly black) and starting_colour_for_photo keeps the fallback; plus the closure-order check. Fails reverted (run, at the real-JPEG assertion).
- The existing #2307 tests pass with the new fixture.

Checks run
- cargo fmt -p lightcraft-engine -p lightcraft-raw
- cargo clippy -p lightcraft-engine -p lightcraft-raw --all-targets -- -D warnings: clean
- cargo clippy -p lightcraft-engine -p lightcraft-raw --lib -- -D warnings (without tests): clean
- cargo test -p lightcraft-engine --lib: 4126 passed, 12 ignored
- cargo test -p lightcraft-raw --lib: 129 passed
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-raw: builds; warnings only in code this change does not touch.
Not run: cargo xtask ci --quick, the full xtask wasm crate set, engine integration tests, ui-egui and mcp suites.

Follow-ups (not in this change)
- crates/engine/src/merge.rs:218 still fits merged DNG colour with starting_colour_tags, which is not infrared-aware: a merge of infrared raws of an unmeasured body with grey JPEGs gets typical-camera tags (noted in the earlier review).
- crates/raw/src/convert.rs:122 drops craft-raw's balanced_with for every model; samples_carry_white_balance re-derives the mark from the sample layout. Carrying balanced_with through (once the develop side is ready for it, see files/load.rs:408) would be a cleaner source of truth.

Draft PR addition
Title unchanged. Add to the body:

Only photos whose camera JPEG is grey and lit change. A nearly black camera JPEG (a dark or pushed frame, nine pixels in ten below a luminance of 0.015) is too dark to show whether it was shot in colour, so it keeps the neutral fallback, as the docs say. Raws whose samples already carry the camera's white balance (Sony's M and S size ARWs: three channels with unit multipliers) keep the neutral fallback and their As Shot. An infrared photo developed with an imported camera profile that has no tone curve keeps that profile's tone fitted on its own colour: the decode gets the stored infrared choice under the profile, for the loupe, thumbnails, import and negative scans alike, and the choice is part of the source's cache identity.

Look version 42 and render cache version 106 stay. Another open pull request uses the same numbers; whichever merges later takes the next ones.

Part of #2307
