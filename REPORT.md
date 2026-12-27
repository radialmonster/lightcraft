PRRT_kwDOU1ac_M7JLUOa: Still true after the merge: the decode carries the infrared look (infrared) and the stored choice (infrared_photo) as two facts; frame_reads compares each by plain equality, now after main's new fits_profiles check (session.rs), and source_facts keeps infrared_fits beside main's fits_profiles (cache.rs). A read whose look or stored choice differs from the photo's doesn't replace its cached decode.
PRRT_kwDOU1ac_M7JQZBE: True, fixed at the cause. The decode now says when its white-balance gains were estimated: the one place in our code that estimates them (ERF and MEF, from the preview or grey world, raw convert.rs fill_estimated_wb) sets ColorData::wb_estimated, colour tags made from that colour keep it, and names_as_shot_white counts only a white the file records. A matrixless ERF with only estimated gains and a lit grey camera JPEG keeps the neutral fallback, its As Shot and its tone, as on main; with recorded gains it takes the typical camera. Main's rendering of every file is unchanged (the field is read only by the typical-camera gate).
PRRT_kwDOU1ac_M7JQZBH: True, fixed. The check of an older Copy as DNG makes its first reference from the decoded input in main's consuming order, before the DNG is decoded, and compares tag by tag and sample by sample as before. Only after a mismatch, and only for a source whose colour the typical camera can change (camera_preview::neutral_may_change_dng_colour, which shares its file rule with the starting colour), is the input read again (hash checked) for a neutral reference. Whole decoded mosaics alive at once: main 2 (reference and DNG) for a match, a mismatch and an unaffected file; d9 3 for each (source, DNG, reference), with two passes for any mismatch; now 2 for each, one pass for a match and for an unaffected file, two only for a mismatch of a source the change can affect. The d9 follow-up on restores_dng (two restore, encode and decode passes on a DNG that matches neither colour) is settled for every file this change can't affect; for an affected source a DNG that matches neither still takes two passes, because both colours are that raw's own conversion and each must be ruled out.
PRRT_kwDOU1ac_M7JQZBK: Settled by the merge of main: LOOK_VERSION 43 and RENDER_CACHE_VERSION 107, after main's 42 and 106, with their history lines.
REVIEW: Since 48586995a the overloaded infrared field is split into the infrared look and the stored choice (d9); main is merged (look 43, render cache 107, main's AsDng refusal kept beside the stored choice for the DNG colour); a white the decoder estimated (ERF, MEF) no longer counts as one the file names, so those files keep main's neutral fallback; and import's legacy Copy as DNG check holds two decoded images as on main, building a neutral second reference only after a mismatch of a source whose colour can differ.

Branch claude/6941-d10
Head: cdc0f23bc00569417d6b89bba9fddd7f7efc94cc
Base: 5169a37701898113726ce5b7a9807bcfe7def1d9 (claude/6941-d9). Two commits: 188f603ae merges upstream/main 9ec9a6037; cdc0f23bc is the fix.

Merge (188f603ae)
Conflicts resolved keeping both sides: version lines (look 43, render cache 107, main's 42 and 106 lines kept); RawDecode gained Default on main, web wire uses ..Default::default(); source_facts and frame_reads keep main's fits_profiles and the branch's infrared_fits; import commit keeps main's AsDng (refuses the infrared look) and the branch's infrared flag (stored choice, DNG colour), set only for AsDng::Yes; the Auto reader keeps main's camera-fit rule in profile_id_of, and infrared_decode gives (look, stored choice) from main's infrared_of and a stored_infrared helper; test DcpProfile literals gained main's default_black_render; docs and What's New keep both sides.

Root cause
PRRT_kwDOU1ac_M7JQZBE. Symptom: a matrixless ERF with a lit grey camera JPEG takes the typical camera's matrices under a white the file never recorded.
- Why: the gate (colour.rs starting_colour_at, `typical`) asks names_as_shot_white, which returned true for any positive wb_multipliers (spectral.rs:132 at d9).
- Why were there multipliers: an ERF or MEF records none (craft-raw erf.rs/mef.rs set None); raw convert.rs decode fills them with estimated_wb (preview's neutral pixels, else grey world).
- Why couldn't the gate tell: RawImage/ColorData carried the gains with no word on where they came from, so every reader had to guess from the values. That is the one decision: the decode result has no provenance for its white. It stops there: the estimator is ours and knows.
Other symptoms of the same cause: the DNG writers (Convert, Export, Copy as DNG) reach the same gate through with_starting_colour_for, so an ERF's DNG would also have taken the typical camera's tags; the restore check of an ERF's older Copy as DNG would build a typical reference first. All are fixed by the same fact, since every path asks the one gate. Tags made from an estimated colour (dng_colour) now keep the mark, so a later reader of those tags in memory doesn't mistake the as-shot neutral made from the estimate for a recorded one.
Every place in the raw crate, craft-raw (our own code) and the engine that fills in, guesses or defaults a white, and what it reports now:
- raw convert.rs fill_estimated_wb (ERF, MEF; full decode and header probe alike): estimated gains, wb_estimated true. The only estimator.
- raw convert.rs finish_sony_ycbcr_wb (RX1RM3 downsized YCbCr): gains from tag 0x7039, recorded; not estimated. Without the tag it leaves the decoder's unit gains.
- raw convert.rs image_color (Sony downsized lossless ARWs): AnalogBalance from the recorded balanced_with; no white guessed.
- craft-raw decoders (ARW linear YCbCr, CR2 sRAW/mRAW, small and four-colour NEFs): unit multipliers for samples already balanced, a layout default, not an estimate; reported as not estimated and still ruled out by samples_carry_white_balance (layout), as at d9. Saying so from the decoder needs a craft-libs field (follow-up).
- craft-raw other decoders and DNG: recorded multipliers or tags, or None.
- raw kelvin_builtin (Nikon presets): a Kelvin scale, not an as-shot white; never read by the gate.
- raw/craft-develop as_shot_white_of: D65 when nothing is recorded; names_as_shot_white is false there, unchanged.
- raw dcp applied_to: keeps the file's white and now its mark.
- raw dngwrite: writes AsShotNeutral from the multipliers (estimated ones too, as on main). A DNG file has no tag for the mark; every DNG writer gives a matrixless raw its starting colour first, so the DNG carries colour matrices and the gate never runs on it.
- merge output.rs: Linear frames get as_shot_neutral (1,1,1) with matrices, not estimated; Camera frames clone the source colour, mark included.
- engine camera_preview dng_colour: as_shot_neutral from the starting white; keeps the source's mark.
- engine files/load.rs, probe.rs, look_fit.rs, merge.rs Frame: read or copy the white, guess none.
- ORF: craft-raw reads recorded gains or none; no ORF work and nothing to pass on.
The origin is never guessed from the values: the gate reads the mark set by the estimator.

PRRT_kwDOU1ac_M7JQZBH. Symptom: the legacy check held three decoded mosaics where main held two, for every file.
- Why: d9 restores_dng took the decoded source and the decoded DNG by reference and built each reference from source.clone() (job.rs at d9 1060-1063).
- Why: to compare against two colours it kept the source alive for the second one and built both on the same path, for every file and before knowing whether the first matched.
- The decision: two references for every file, made from one retained source. Fixed by restoring main's order (consume the source into the first reference, then decode the DNG) and making the second only when it can matter: after a mismatch, for a source whose DNG colour depends on the neutral choice. That source is read and decoded again instead of retained, so no third mosaic is ever alive. The eligibility rule (no colour matrices, none measured for the model, typical_camera_reads_white) is the file part of the typical-camera gate, and starting_colour_at now uses the same typical_camera_reads_white and measured_camera helpers, so the two can't drift. It over-approximates only by the JPEG judgement (black and white, lit), which costs the extra pass only on a mismatch.
Earlier rounds: this pull request is on its tenth round. What the rounds had in common: one value carrying two meanings that each reader had to re-derive (the infrared field until d9; here the multipliers that were either recorded or estimated). This round removes the second instance at the source by giving the value its provenance, read by one gate. The restore fix removes state (the retained source) rather than adding a check.
Simpler designs considered: a bool on RawImage (49 constructors, and RawInfo would need it too); a field on ColorData sits next to the existing balanced_with provenance, rides along with every copy of the colour (RawInfo, dcp, merge frames), and serializes only when true, so stored files are unchanged. Retaining the decoded source for a second reference is the d9 design the note rejects; keeping the input bytes for it would hold one more file in memory on every check, so the input is re-read only on the rare path.

Neighbour list
- names_as_shot_white: only reader is the typical-camera gate (colour.rs). Changed.
- starting_colour_at / starting_colour_for_photo / starting_colour_tags_for / with_starting_colour_for: loupe, thumbnails, import, Convert/Export/Copy as DNG, Photo Merge tags all go through it. Covered by the one gate.
- ColorData literals (raw dcp, merge output, engine dng_colour, tests): changed (field set or carried).
- ColorData equality: same_dng_image and DngImage compare decoded DNGs (mark false on both sides); Convert to DNG compares the written DNG decoded back with candidates. Not affected.
- Serialization: RawInfo/ColorData serialize the field only when true; older stored info reads false. Header info of an ERF now carries it; no cache key hashes ColorData. Not affected.
- CPU, GPU, web worker: the web worker decodes with lightcraft_raw::decode, so it gets the mark; the gate runs at decode. Covered.
- Caches: RENDER_CACHE_VERSION 107 and LOOK_VERSION 43 re-render and re-fit everything once; ERFs return to main's colour.
- Older DNGs: the restore check accepts the neutral or the typical colour as before; changed only in memory and when the second reference is made.
- probe_legacy_dng when the input changes between the two reads: the second read checks the hash again and refuses. Covered.
- Undo/redo, photo switch, copy/paste, sync, presets, CLI, control channel, MCP: no settings changed; they reach the same decode. Not affected.
- A stopped or failed restore check: returns not matched, as on main.
- ORF: no change.

Tests
New:
- raw convert::tests::an_estimated_white_is_marked_as_estimated: a synthetic ERF (our own TIFF writer, no preview) decodes with grey-world gains marked estimated, also from the header probe, and names no white; the same gains unmarked do; an MEF's estimate is marked; a clipped frame gives no estimate and no mark.
- engine camera_preview::tests::an_estimated_white_keeps_the_fallback_and_a_recorded_one_takes_the_typical_camera: a matrixless ERF with a lit grey JPEG and estimated gains keeps the neutral fallback, its colour, its As Shot and its tone; the same with recorded gains takes the typical camera; its DNG colour is the neutral fallback's and keeps the mark.
Rewritten:
- import::job::tests::restore_verifies_a_dng_converted_before_typical_camera_colour: current DNG restores with no second read; legacy DNG restores with one; a changed DNG is refused after one; no DNG refuses with none; a file the change can't affect refuses a changed DNG without a second read.
- restore_verifies_both_sony_dng_generations_and_rejects_changed_colour: the second read panics if made (these ARWs can't take the typical camera).
Without the change: the new tests don't compile on d9 (no wb_estimated field, new restores_dng signature); the half-right runs stand in for the revert.
Half-right versions (each failed at least one of the tests above; files restored after each):
- H1a the estimate not marked: raw test fails.
- H1b names_as_shot_white ignores the mark (d9's rule): raw and engine tests fail.
- H1c the mark only for multipliers, not for an as-shot neutral made from them: engine test fails.
- H1d dng_colour drops the mark: engine test fails.
- H2a second reference for every mismatch (no eligibility): both restore tests fail.
- H2b eligibility never: legacy DNG refused, fails.
- H2c both references made before the first comparison (d9's cost): both fail.
- H2d eligibility without the white rule: unaffected-file case fails.
Not caught by a test: the number of decoded mosaics alive at once; checked by reading (restore_reference consumes source and bytes, the DNG is decoded after it, the first reference is dropped before the second read).

Regression pass (inputs whose result differs)
Against d9: matrixless ERFs and MEFs with a grey camera JPEG keep the neutral fallback (and their DNGs its tags) instead of the typical camera; that is the note's ask. Legacy restore: same accept/refuse result for every input; fewer mosaics and no second pass for a match or an unaffected file. Against main, for files that are not ERF or MEF: unchanged from d9's list (typical camera colour, DNG colour, keys under a profile, frame_reads, auto_read, negative_read, Convert to DNG). ERF/MEF now render as on main. The restore check accepts an older neutral DNG for an affected source (intended) and otherwise decides as main.
Outside reader's pass: probe_legacy_dng runs on the import's preparing thread, not the UI; no message; no value saved by one path and read by another (the mark is set and read in the same decode); no delayed cleanup, background jobs or fixed waits; tests are synchronous.

Checks (at cdc0f23bc unless said, RUST_TEST_THREADS=2)
- cargo fmt --all: clean (it reformatted two merged lines, folded into the merge commit before pushing).
- cargo clippy -p lightcraft-raw -p lightcraft-merge -p lightcraft-engine -p lightcraft-web --all-targets -- -D warnings: clean.
- cargo test -p lightcraft-raw --lib: 132 passed.
- cargo test -p lightcraft-engine --lib -- infrared camera_preview convert dng import::job negative thumbnail_hash media: 556 passed, 1 ignored.
- cargo test -p lightcraft-web --lib: 91 passed.
- cargo test -p lightcraft-merge --lib: 29 passed (a ColorData literal changed there).
- cargo xtask wasm: passes (after installing the wasm32 target here); its warnings are dead-code warnings in main's code, none in lines this PR touches.
- cargo check --workspace --tests: clean (after the merge and after the fix).
- Half-right runs as listed.
Not run: the brief's test set on the merge commit alone (it was compile-checked only), full engine and web suites, integration tests, ui-egui, mcp, cargo xtask ci, a real ERF or MEF from the corpus, the app on screen.

Follow-ups
- craft-libs: decoders that hand over already balanced samples with unit multipliers could say so as a fact (as balanced_with does for ARW), so samples_carry_white_balance need not judge by layout. Scenario: a future three-channel raw with unit multipliers that are a recorded white would be ruled out. Not in this PR (decoders live in craft-libs).
- From d9, unchanged: needless re-decode when the stored infrared choice changes under a profile with its own tone curve; merge.rs still uses starting_colour_tags (neutral false) while main refuses merges of infrared photos.
- Import Copy as DNG takes the stored infrared choice from the Auto reader while main's AsDng uses the ScanReader's predicted photo; both read the same presets and sidecar, but one predictor would be simpler (job.rs, the Transfer's infrared).

Draft PR body (final state)
Part of #2307

## What

A raw whose camera JPEG is grey (shot in a monochrome picture style, or a colour scene almost without colour) teaches the camera look no colour. When LightCraft has neither a camera profile nor measured colour for that model, such a photo started from the neutral fallback, which takes camera RGB as sRGB, and opened with about half the colour of the same body's photos shot in colour.

It now starts from a typical camera's colour (`spectral::typical`: the mean of the spectral table's rows under Illuminant A and D65), with the tone curve still fitted to its grey JPEG. On the files measured, chroma is 0.88 to 1.24 of the same photo shot in colour, where it was 0.42 to 0.60. It is approximate; a profile made with `lightcraft-cli calibrate` fits a camera's own colour.

## When it applies

The colour is chosen in one place (`starting_colour_at`), which the loupe, thumbnails, import and every DNG writer reach. The typical camera stands in only when all of these hold:
- the camera JPEG is black and white: every pixel but one in a thousand has its channels within 0.002 of each other (`mono::Grey`). A nearly black JPEG (a dark or pushed frame) can't show whether it was shot in colour and keeps the fallback; a low-key black-and-white frame with enough lit grey takes the typical camera;
- the model has no camera profile and no measured matrices;
- the file records its as-shot white (`names_as_shot_white`). A white the decoder estimates is not one the file records: Epson ERFs and Mamiya MEFs record none, and the white balance estimated for them from the preview or grey world (`ColorData::wb_estimated`, set where the estimate is made) stays their As Shot, so they keep the fallback. Raws whose samples already carry the camera's white balance (medium and small size raws with unit multipliers) name none either and keep the fallback and their As Shot;
- the photo is not marked infrared.

Photos whose JPEG has colour render as before.

## Infrared photos

An infrared photo keeps the neutral fallback, as before. Under an imported camera profile, which turns the infrared look off, the photo's stored infrared choice still matters: a profile without its own tone curve keeps the tone fitted to the camera JPEG, and for an infrared photo that tone is fitted on its own colour, never a typical camera's. The decode carries the infrared look (`infrared`, as before) and the stored choice (`infrared_photo`) as two separate facts. Only the kept-tone fit reads the stored choice, and every cache check compares each fact by plain equality. Under a profile the choice changes only the tone the source reports, not its pixels, so a read with settings whose stored choice differs, such as a preset's preview, doesn't replace the photo's cached decode, and failed negative measurements are kept when the choice changes. The stored choice is part of the source's cache identity only where the infrared look doesn't already imply it, so no existing key changes.

## DNGs

Convert to DNG, Export as DNG and import Copy as DNG write the colour tags the photo opens with: a typical camera's for the photos above, the neutral fallback's for a photo or same-file virtual copy that stores the infrared choice (also under a profile). The infrared look itself is still refused by Convert, Export and Copy as DNG. Convert to DNG reuses an existing DNG only when it is the same image as this conversion's, as on main, with one read and one encode per raw. Converting such a raw to DNG again writes a second DNG in the new colour beside the one converted before, which is left as it was.

Import's check of an earlier Copy as DNG accepts either colour, since both are that raw's own conversion, still compared tag by tag and sample by sample. It works as on main, holding at most two decoded images: the reference is made from the decoded input before the DNG is decoded. Only when that comparison fails, and only for a raw whose colour the typical camera can change, is the input read again (its hash checked) for a second reference in the neutral colour.

## Caches

`LOOK_VERSION` is 43 and `RENDER_CACHE_VERSION` is 107, so looks are fitted and thumbnails rendered again.

## Docs

`docs/camera-preview-colour.md` describes the choice and the measurements; What's New has an entry.

## Tests

- camera_preview: grey JPEG of an unmeasured model is more colourful than the fallback; no as-shot white, an estimated white (ERF), infrared, nearly black and pre-balanced layouts keep the fallback and their As Shot, and the ERF with recorded gains takes the typical camera; low-key black-and-white frames take the typical camera; an infrared photo's kept tone is fitted without a typical camera's colour; infrared and estimated-white DNG colour is the fallback's.
- raw: an ERF's and an MEF's estimated white is marked as estimated, from the full decode and the header probe, and names no white of the file's own.
- media: a table over camera profile (none, with its own tone curve, without one) and stored choice for the decode's facts, pixels, reported tone, cached-decode reuse and source identity; the web worker job sends only the infrared look.
- convert, export, import: DNG colour for infrared and other photos, reuse only of a DNG that develops as the photo does, and import's check of older Copy as DNG files, with a second reference only after a mismatch and only for a raw whose colour can differ.

Checks run: fmt, clippy -D warnings (raw, merge, engine, web), raw lib tests, engine tests for infrared, camera_preview, convert, dng, import::job, negative, thumbnail_hash and media, web and merge lib tests, the wasm check. Not run: full suites, integration tests, ui-egui, mcp, cargo xtask ci.
