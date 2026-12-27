Branch claude/6941-d8, head 972aa8a1ea73d03fc4f2842b2f1247ba810fc901, base 2d4cd420c (claude/6941-d7); no merge of main.
Two commits, not one: 7828a9108 (the change) was pushed as soon as it compiled, then the new test failed on how it read As Shot, and 972aa8a1e fixes the test. Force-pushing is not allowed, so both stay; squash on merge.

Decision applied (d6 review finding 1 vs d7 review findings 1 and 2)
Convert to DNG reuses a DNG only when it develops the same as the photo does now. A DNG converted before typical camera colour holds the neutral fallback's tags and develops otherwise (another forward matrix), so it is not reused: it stays byte-identical and the new DNG, in the photo's colour, takes the next free name (shot-2.dng).

What changed
- cmd/convert.rs write_or_find_dng: the second pass is gone (the loop, has_other_dng, the second read, conversion_colours). One read, one encode, one look for a match, as on main. The read closure (write_or_find_dng_for -> write_or_find_dng) and the encode_verified_raw split stay, because the test needs them to give a decoded raw and count reads (the fixture's bytes are a TIFF with a camera JPEG, not a decodable raw).
- import/job.rs: back to d6 (restores_dng accepts either colour, matches(false) || matches(true)). conversion_colours didn't make it clearer with one user, so it is removed. The import probe keeps a record that already points at a neutral DNG on it: nothing about how that photo looks changes.
- files.rs: a test-only helper, as_shot_shown, giving the As Shot temperature and tint a raw shows as loading gives it (WbScaleOf on the decoded raw, balanced_white of the starting colour). No production change.
- docs/whats-new.md: one sentence: converting such a raw to DNG again writes a second DNG in the new colour beside the one converted before, which is left as it was.
- Web loader and worker change and its test (d7): kept unchanged.
- Help text (convert.rs, "same raw data and sensor/colour tags is reused") and parity row LRC-LIB-CONVERT: already true again, unchanged.

Root cause check
The reuse rule is same_dng_image: would two decoded DNGs develop the same. d7 bent it for older files; d8 keeps the rule. Deeper look: I checked whether a DNG in the current colour really develops like the photo on the raw. The white the fit starts from differs (raw 0.345,0.352; DNG 0.313,0.324), which first failed my test, but that is not what the person sees: such a raw is on the relative scale and shows As Shot 6500 K / 0, and the DNG declares that white (WbScaleOf::dng_white), so As Shot reads 6500 / 0 on both; the white-balance gains and the colour matrix at As Shot agree to 2e-3. No deeper fault.

Neighbour list
- find_same_dng / same_dng_image (Convert reuse): changed back to one comparison.
- Redo proof (check_dng_redo, ConversionProof.image): covered; the stored image is the photo's own encode, tested.
- held_in_library / held_in_batch: covered. A neutral DNG held by another photo no longer matches, so the convert writes shot-2.dng instead of skipping "already in the library" (differs from main; intended by the decision).
- Undo then Convert again: covered; the d8 DNG (current colour) is reused with one read (test case "this version's DNG").
- Import probe (probe_legacy_dng / restores_dng): not affected, either colour, d6 code.
- Copy as DNG (import/commit.rs write_dng_with), Export as DNG (export/prepare.rs), Photo Merge (merge.rs:218): not affected, each writes a new file and looks nothing up.
- Infrared or stored-choice photos (neutral_dng_colour): covered; their own neutral DNG is reused, a typical-colour DNG is not.
- Web loader/worker: not affected by d8 (d7 change kept).
- CLI, control channel, MCP: they call the same command; not affected beyond the above.
- Failure part way: one read; a failed read or encode writes nothing, as main. Nothing is committed before the batch's final check.
- Cost on the UI thread: back to main's (one read and encode per raw); the d7 has_other_dng probe and second encode are gone.

Tests
cmd::convert::tests::converting_reuses_only_a_dng_that_develops_as_the_photo_does (replaces d7's test). Cases: an earlier neutral DNG beside the raw (not reused, left byte-identical, new one is shot-2.dng, holds the photo's colour, As Shot 6500/0 plus gains and matrix equal the photo's develop on the raw; the earlier DNG's develop is checked to differ); this version's DNG (reused); no DNG (shot.dng); an infrared photo's own neutral DNG (reused); a typical-colour DNG for an infrared photo (not reused, shot-2.dng). One read of the raw in every case; Redo's image is the photo's own colour.
Half-right versions tried, each fails the test:
- d7's second pass with reuse (the revert): fails "an earlier neutral DNG" (reused).
- a second pass that re-reads and encodes but never reuses: fails "one read of the raw" (2).
- every new DNG in the neutral colour: fails "an earlier neutral DNG" (it then matches and is reused).
Not tried: a version that overwrites shot.dng (write_new_unique_open can't); the byte-identical assertion covers it.

Regression pass (whole diff against main, inputs whose result differs)
I re-checked the d6 and d7 reviews' lists; unchanged by d8: starting_colour_at (grey JPEG, no measured matrices, not infrared, not pre-balanced, named white: typical camera; intended), DNG writers' colour (neutral for a stored infrared choice; intended), source and cache keys under an imported profile (intended; needless re-decodes stay follow-ups), frame_reads store (intended), probe_legacy_dng (either colour; intended), auto_read/negative_read decode choice (intended), web loader/worker (infrared only without a profile; unreachable today), LOOK_VERSION 42 / RENDER_CACHE_VERSION 106 (note only).
New or changed at d8:
- Convert, raw of this kind with an older neutral DNG beside it: main reuses it; now shot-2.dng in the photo's colour, the old file untouched. Intended (decision; What's New says so).
- Same, the older DNG held by another library photo: main skips "already in the library"; now shot-2.dng is written and the photo relinked. Intended: the held file is not this photo's conversion any more.
- Any raw with its own matrices or a colour JPEG: both colours are identical, so the result is main's, with main's single read (d7's doubled work is gone).
- Infrared / stored-choice photos: same as main.

Outside reader's pass (checked)
- Work or folder probes on the UI thread: Convert still runs in the command, as on main; d8 removes d7's extra probe and second decode. Nothing new.
- Success after partial or no work: reused/converted flags come from the one encode; no change.
- A value saved by one path used unchecked by another: the stored infrared choice -> neutral colour is read from the photo group at convert time and from the import settings for Copy as DNG; the import probe accepts both colours. Nothing new.
- Reply built from current state instead of the job's own: the Redo proof is the job's own encode. Fine.
- Delayed cleanup on something since reused; two background jobs on one folder: none added (write_new_unique_open never replaces a file).
- Fixed frame counts or waits in tests: none in the diff.

Checks run (RUST_TEST_THREADS=2, at 972aa8a1e)
- cargo test -p lightcraft-engine --lib -- convert dng import::job infrared camera_preview: 320 passed, 1 ignored.
- cargo test -p lightcraft-web --lib -- a_file_job_under_a_camera_profile the_web_loader worker_reads_originals wire::: 19 passed.
- Revert and half-right runs above (each fails the new test).
- cargo clippy -p lightcraft-engine -p lightcraft-web --lib --tests -- -D warnings: clean.
- cargo fmt --check (engine, web), git diff --check, CRLF, other vendors' names in added lines: clean.
- cargo xtask wasm: passes (warnings only in ui-egui, not touched).
Not run: full engine and web lib suites, integration tests, ui-egui, mcp, cargo xtask ci, a real-raw corpus conversion.

PRRT_kwDOU1ac_M7JLUOa: Correction: under a profile the stored infrared choice doesn't change the decoded pixels, only the kept tone the source reports (camera_tone). So the fix is the store rule alone: frame_reads doesn't let a read with another stored choice replace the photo's cached decode. Failed negative measurements are kept when the choice changes, since the pixels they measured are the same.
REVIEW: Since the last review the kept-tone forgetting is gone and the fixture matches the decoder (same pixels, another camera_tone); the web loader and worker send no infrared look where they drop the camera profile; and Convert to DNG reuses a DNG only when it develops the same as the photo does now, with one read as before, so a DNG converted before typical camera colour is left as it was and the new one takes the next name.

PR body (final state). Keep the d6 sentence: "Under a profile the choice changes only the tone the source reports, not its pixels, so a read with settings whose stored choice differs, such as a preset's preview, doesn't replace the photo's cached decode."
Add after the sentence on Convert, Copy and Export colour: "Converting such a raw to DNG again writes a second DNG in the new colour beside the one converted before, which is left as it was."
(No reuse sentence.)

Follow-ups (unchanged; main or earlier commits behave the same)
- Needless re-decode under a profile with its own tone curve or no longer imported: quick.rs:225 (source_identity), cache.rs:702 (infrared_fits).
- merge.rs:218 still uses starting_colour_tags (neutral false).
- restores_dng can run two restore+encode+decode passes on a DNG that matches neither colour (import probe only).
