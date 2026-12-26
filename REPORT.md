# 6980-r3: review finding on r2 (draft PR #6980)

Branch: claude/6980-r3, head 433525916. Base: 4280429ff (claude/6980-r2), on 5247b539e (r1), on PR head bbd5c8202 and main 47d9fef1b. One commit, not rebased.

## Root cause
An offline record's file import look, the single-row case included, is applied before the row's packet is read (offline_row_look / offline_start_look run before merge_catalog_xmp). A packet naming the camera (lc:scanCamera) sets meta.camera only afterwards, so a default preset whose profile is a LUT made for another camera went on the record unfitted (kept=false), and nothing refits it later. A file import does not have this problem: it reads the camera from the file before the import look. r2 made the multi-row case agree with the single-row bug.

## Change
crates/engine/src/lightroom_catalog.rs: new fit_offline_look, called once per row right after the row's packet is merged (before the settings text), when that row put an offline import look on the record (an untouched row, or an edited row that kept the look). It applies presets::fit_profile against the record's composed camera, with the camera defaults' profile as its own: the import look's profile gives way, the settings' profile too while it is still the look's (a packet's own profile choice is left to merge_into's rule), and the row counts as kept. Same rule for the single row and every later row, since each row refits the stored start look against the camera the record has then.
Preset choice: unchanged from r2. The preset is the one picked for the record as it is made, before any packet names a camera (the global raw default, not a camera-specific one); only its profile follows the camera the record ends up with. Whether the per-camera preset should also follow the composed camera is left to the maintainer, stated in the PR body.

## Tests
- Restored main's test an_untouched_later_row_of_a_staged_record_gives_it_the_rows_own_develop_state to its main/r1 form exactly (oracle: apply_import_look on the final record, kept only for "our packet + preset"). Fails on 4280429ff (lightroom_catalog.rs reverted), passes with the fix.
- New an_offline_record_keeps_its_own_profile_over_a_default_preset_made_for_another_camera: untouched offline row with a packet naming X2, preset naming an S1-only LUT; alone, and followed by an untouched row with no packet. Expects own profile in settings and import look, the preset's sharpening still on, keptOwnProfile reported. Fails on 4280429ff ("one row: the settings keep the record's own profile"), passes with the fix.
- r1's and r2's tests (edited later row keeps the look; every untouched row gets the look picked as made; unreadable later settings) still pass.

## Checks
Ran: cargo fmt --all --check (ok); cargo clippy -p lightcraft-engine --all-targets -D warnings (ok; a first version tripped cognitive_complexity 31/30 on apply_prepared, fixed by moving the branch into the helper); RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib (4135 passed, 0 failed, 12 ignored); revert runs above.
cargo xtask wasm (ok, after installing the wasm32 target; ui-egui warnings only, pre-existing).
Not run: cargo xtask ci / --quick, engine integration tests, ui-egui, mcp and cli suites.

## Follow-ups
- Review nits not addressed (kept small): r2's new tests still assert some fixture values (camera string, sharpening).
- If keep_develop were ever true for an offline staged record, fit_offline_look would leave a fitted import_look under restored settings (lightroom_catalog.rs ~2058); not reachable today for new offline records (existing_id is None).

## Reply for thread 1 (PRRT_kwDOU1ac_M7JC2BX)
The look is picked once, from the record as it is made, so a camera an earlier row's packet names can't pick another preset for a later row (4280429ff). Review then found the other half: the look went on before any packet named the camera, so a default preset's profile made for another camera stayed on the record. 433525916 fits the look's profile to the camera the record has after each row's packet, for a single row and later rows alike, as a file import does; the existing test is back to its original expectation and a new test covers one row and an untouched row after it. The preset itself still follows the record as made (no camera); only its profile follows the camera.

## Reply for thread 2 (PRRT_kwDOU1ac_M7JDg6C)
This follows main's rule for library photos: a later row whose settings text can't be read is still an edited row and gives what it gives alone, with a warning (a_later_catalog_row_with_unreadable_settings_gives_what_it_gives_alone, from #6298). Records an earlier row added now behave the same, and a new test covers malformed text with and without a valid packet. Keeping the earlier edit instead would change both paths and that test, so it is left to a maintainer.

## Draft PR title and body
Title: Catalogue import: an edited later row of a new offline record is its own edit

Body:
When two rows of an imported catalogue name a file that is not in the library yet (an offline file, say), the first row adds the record and the later rows compose onto it. An edited later row kept the earlier row's develop settings under its own, so a record with one row setting Exposure and a later row setting Contrast ended with both. Importing the same catalogue again found the record in the library and gave each edited row a fresh start, so the photo lost the Exposure: the same catalogue gave different settings depending on whether the file was already in the library.

A later row with an edit of its own (settings text, or a packet with a develop value) now starts from the state the record was made with, as an untouched row already does and as the same row does for a library photo. The test for an edit of its own is shared with the library path, so a later row whose settings text can't be read is an edited row here too, as it is for a library photo. Metadata still composes across rows.

The file import look of such a record is picked once, from the record as it is made, before any row's packet adds metadata. Every untouched row puts that look on, and an edited row after an untouched one keeps it, as a library photo keeps its stored one. Before, each untouched row picked the default preset again from the metadata the earlier rows had composed, so a camera named in an earlier row's packet could select a preset made for that camera.

Which camera the preset choice follows: the record as it is made, before any packet names a camera, so a record gets the global default preset, not a camera-specific one its packet's camera would select. The preset's profile does follow the camera the record ends up with: once a row's packet (or an earlier row's) names the camera, a profile in the look made for another camera gives way to the record's own, in its settings and its import look, and the import counts it as kept, as a file import of that camera's file does. This holds for a record made from one row too; before, a raw could end up shown through a profile made for another camera. Whether the preset choice should also follow that camera is open for review.

Fixes #6953
