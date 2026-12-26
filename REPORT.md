# 6941-d2

Branch claude/6941-d2, head 4af42d2f7fb20c2b5686c8fcce7aa1b09a071ca6, base f2381a6dcc3f09d53beddf38f170b6093382b584 (claude/6941-d1). One commit. Does findings 1, 2 and 3 of review-6941-d1.

Root causes and changes
1. Pre-balanced samples (finding 1). samples_carry_white_balance required RawFormat::Arw, but craft-raw at ef61dfc delivers four kinds of raws already white balanced as cpp 3, cfa None, wb_multipliers Some([1;3]): Sony M/S ARW (arw.rs ~841), Canon sRAW/mRAW CR2 (cr2/sraw.rs ~396), Nikon small NEF (nef.rs small_raw ~827) and the CYGM Coolpix E5700 NEF (nef.rs ~405/432, "the converted CYGM data is already balanced"). The rule now judges the layout alone (cpp 3, no CFA, unit multipliers). Every other decoder delivers cpp 1 with a CFA; DNGs come with wb_multipliers None and their own matrices and are not file_local_look. The check only gates the typical camera, which is new in this PR, so all four layouts keep exactly what they have on main: the neutral fallback (or their measured spectral matrices, which still apply), their As Shot and their monochrome tone fit.
2. DNG colour under a profile (finding 2). The three DNG writers keyed the neutral colour on uses_infrared, false under any dcp id. Export as DNG: Work::File gets a separate `neutral` = media::decodes_infrared(p, d, true); the refusal stays on `infrared` (uses_infrared); with_starting_colour_for(raw, bytes, neutral) replaces with_starting_colour, which now has only test callers and is #[cfg(test)] (re-export moved to the test group). Convert to DNG: new neutral_dng_colour(group) = any photo or same-source copy with decodes_infrared(.., true), passed to write_or_find_dng_for/encode_verified_dng (was a literal false); the skip on uses_infrared is unchanged. Import Copy as DNG: AutoReader::develops_infrared became stores_infrared = decode_infrared(info, sidecar, true, true), i.e. the stored choice also under an imported (or no longer imported) profile.
3. Lit low-key frames (finding 3). Grey.nearly_black used the tone fallback's "9 in 10 pixels below 0.015". It now uses mono::too_dark_to_tell: fewer than 256 pixels of luminance >= 0.015, or fewer than one in 500 (twice the coloured share monochrome tolerates). fit_dark_tone is back to its inline rule, byte for byte as on upstream main.
Docs (camera-preview-colour.md), What's New and code comments now say this; the test comment nit ("a mosaic sensor's file") is fixed.

Tests (RUST_TEST_THREADS=2)
- camera_preview::tests::raws_whose_samples_carry_the_white_balance_keep_the_fallback_and_their_as_shot: now loops over ARW and CR2. Reverted to the ARW-only rule it fails at the CR2 case (tests.rs:1286). Run.
- camera_preview::tests::a_low_key_black_and_white_jpeg_with_lit_grey_takes_the_typical_camera (new): a grey JPEG that is >= 90 % black with about one pixel in twenty lit grey gives Grey { black_and_white, !nearly_black } and the typical camera. Reverted to the 9-in-10 rule it fails (tests.rs:1339). Run.
- export::tests::dng_export_keeps_the_colour_of_a_stored_infrared_choice_under_a_profile (new, Export as DNG, through prepare_export and a #[cfg(test)] accessor on PreparedExport): stored choice under a dcp id gives neutral, no choice does not. Fails with `neutral: false` (export/tests.rs:2922). Run.
- cmd::convert::tests::convert_to_dng_keeps_the_colour_of_a_stored_infrared_choice_under_a_profile (new, Convert to DNG, through converted_source_group and neutral_dng_colour): the photo's or the same-file copy's stored choice. Fails with uses_infrared (convert.rs:1287). Run.
- import::auto_read::tests::copy_as_dng_knows_an_infrared_photo (import Copy as DNG): its last assertion now expects the stored choice under a dcp id, plus an off case. Fails with the old develops_infrared body (auto_read.rs:622). Run.
- The three writer tests share no code with each other. None writes a DNG end to end: a synthetic file cannot show the colour (synthetic DNGs carry matrices, and DNG is not a format that takes the typical camera); the shared colour step is covered by an_infrared_photos_dng_colour_is_not_a_typical_cameras.

Checks run
- cargo fmt -p lightcraft-engine -p lightcraft-raw -- --check: clean. git diff --check: clean.
- cargo clippy -p lightcraft-engine -p lightcraft-raw --all-targets -- -D warnings: clean.
- cargo clippy -p lightcraft-engine -p lightcraft-raw --lib -- -D warnings: clean.
- cargo test -p lightcraft-engine -p lightcraft-raw --lib (RUST_TEST_THREADS=2): engine 4129 passed, 12 ignored; raw 129 passed.
Not run: cargo xtask ci --quick, the wasm check (no wasm-specific code touched; lightcraft-raw changed one predicate), engine integration tests, ui-egui and mcp suites.

Follow-ups (not in this change)
- crates/engine/src/merge.rs:218: merged DNG colour still uses starting_colour_tags, not infrared-aware (noted before).
- crates/raw/src/convert.rs:136 (color) drops craft-raw's balanced_with; a decoder mark would replace the layout guess.
- crates/engine/src/media/session.rs:1138 and crates/engine/src/lib.rs:1582 still compare uses_infrared (review nit: memory or an extra decode only).

Replies (for f2381a6dc and 4af42d2f7 together)
- PRRT_kwDOU1ac_M7JHlO1: Fixed. starting_colour and starting_colour_tags_with_correction are #[cfg(test)], and so is with_starting_colour, which lost its last production caller when Export as DNG moved to with_starting_colour_for; their re-exports are in the test group and the docs point at the production functions. cargo clippy -p lightcraft-engine --lib -- -D warnings passes.
- PRRT_kwDOU1ac_M7JHlO4: Fixed. media::decodes_infrared gives the decode the stored infrared choice when it develops with an imported camera profile, for the loupe, thumbnails, import Auto and negative scans; the choice is part of the source's cache identity and a source decoded without it does not stand in. Export as DNG, Convert to DNG and import Copy as DNG also choose the DNG's colour with the stored choice under a profile, while their refusals of the infrared look are unchanged. Tests go through the render job's source and each writer's own decision.
- PRRT_kwDOU1ac_M7JIy6F: Fixed by keeping such raws off the typical camera rather than moving the As Shot read: lightcraft_raw::samples_carry_white_balance recognises samples delivered already white balanced by their layout (three channels, no colour filter pattern, unit multipliers), which covers Sony M/S ARWs, Canon sRAW/mRAW CR2s, Nikon small NEFs and the four-colour Coolpix NEFs. They keep the neutral fallback and the As Shot they have on main; the test checks the As Shot is unchanged for an ARW and a CR2.
- PRRT_kwDOU1ac_M7JIy6H: Fixed in the code, so it matches the description: a black-and-white JPEG needs at least 256 lit pixels (luminance 0.015 or more), and at least one in 500, before it takes the typical camera. A dark or pushed colour frame keeps the fallback; a low-key black-and-white frame with lit grey areas does not. The near-black tone fallback keeps its own rule.
- REVIEW (wanikhawar): P1 fixed (test-only wrappers and the re-export are #[cfg(test)], the library lint passes). P2 fixed: the stored infrared choice reaches the kept-tone fit through the normal source and decode entry point under an imported profile, is in the source cache identity, and is tested through the render job's source; the DNG writers follow the same choice. Look version 42 and render cache 106 still clash with #7013; whichever merges second takes the next numbers.

Draft PR addition (title unchanged; replaces the d1 addition)

Only photos whose camera JPEG is grey and lit change. A JPEG with too few lit pixels to tell (fewer than 256, or fewer than one in 500, at a luminance of 0.015 or more) is too dark to show whether it was shot in colour, so it keeps the neutral fallback; a low-key black-and-white frame with lit grey areas takes the typical camera like a brighter one. Raws whose samples already carry the camera's white balance, recognised by their layout (three channels, no colour filter pattern, unit multipliers: Sony's M and S size ARWs, Canon's sRAW and mRAW, Nikon's small NEFs), keep the neutral fallback and their As Shot. An infrared photo developed with an imported camera profile that has no tone curve keeps that profile's tone fitted on its own colour: the decode gets the stored infrared choice under the profile, for the loupe, thumbnails, import and negative scans alike, and the choice is part of the source's cache identity. Its DNG from Export as DNG, Convert to DNG or import Copy as DNG keeps the neutral colour too; the infrared look itself is still refused by Export and Convert to DNG, as before.

Look version 42 and render cache version 106 stay. Another open pull request uses the same numbers; whichever merges later takes the next ones.

Part of #2307
