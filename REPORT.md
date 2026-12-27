PRRT_kwDOU1ac_M7JLUOa: Correction: the decode now carries the stored infrared choice as its own fact (infrared_photo) beside the infrared look (infrared, main's meaning), so frame_reads compares each by plain equality and tests no camera profile: a read whose look or stored choice differs from the photo's doesn't replace its cached decode. Under a profile the choice changes only the tone the source reports, not its pixels, so failed negative measurements are kept when it changes.
REVIEW: Since 48586995a the overloaded infrared field is split in two: infrared keeps main's meaning (the infrared look) everywhere, and a new infrared_photo carries the stored choice, read only by the kept-tone fit under a camera profile and compared by plain equality; the per-caller profile checks in frame_reads, the web worker job and loader, and the decode's infrared refusal are gone, and Convert to DNG reuses a DNG only when it develops as the photo does (one read and one encode, as on main).

Branch claude/6941-d9
Head: 5169a37701898113726ce5b7a9807bcfe7def1d9
Base: 972aa8a1e (claude/6941-d8), one commit on top, no merge of main. Merge base with main: e8d58db2d.

Root cause
Symptom chain (d8 review finding 1): in the web app with workers, a raw with a stored infrared choice under an imported camera profile would be decoded by the worker with the infrared camera look on.
- Why: WireJob::from_job sent src.infrared for Loaded and Fit sources (apps/lightcraft-web/src/wire.rs:173-174 at d8), and the worker fits the infrared look from that bit (wire.rs:358-365).
- Why was the bit on: at d8 a source decoded under a camera profile carried the stored choice in `infrared` (media/quick.rs:180 decodes_infrared, set by media/cache.rs:508), while a source without one carried the look.
- Why: f2381a6dc needed the stored choice inside the decode (the kept tone under a profile is fitted on the photo's own colour, files/load.rs:144) and gave it the existing field instead of a field of its own. That is the one decision: one field, two meanings chosen by whether a profile is attached. It leaves this code here.
Other symptoms of the same cause, each fixed earlier by a check at one caller: frame_reads store rule (thread PRRT_kwDOU1ac_M7JLUOa, session.rs:1141-1144 at d8), the web worker File arm and the inline loader (d7: wire.rs:172, store.rs:152), the decode's "infrared needs raw data" refusal (source.rs:475), infrared_fits' `!a.from_proxy && a.camera_profile.is_some()` (cache.rs:703). Every round so far patched one more reader; what they had in common is that each reader had to re-derive the meaning from the profile. The Loaded/Fit arms were the reader the last round missed.
Fix at the cause: two fields. `infrared` means the infrared look as on main (uses_infrared) on RawDecode, SourceRef::File and DecodedSource; `infrared_photo` (new) is the stored choice of a photo with a fitted look (media::infrared_photo = fitted_look && settings.infrared), whatever profile is chosen. Nothing reads a field whose meaning depends on the profile, and all of the special cases above are removed. Simpler design considered first (by reading, and as half-right run H3): set the new field only when a profile is attached (as the review suggested). Then every comparer would again need to know whether the source had a profile to know the expected value; recording the stored choice always and reading it only under a profile keeps every comparison a plain equality. A single enum (Off / Look / KeptTone) was the other option; it would rewrite every main reader of `infrared` and every constructor, for the same effect.

Readers (before at d8 -> now)
- files/load.rs:144 kept tone under a profile: with.infrared (stored under a profile) -> with.infrared_photo.
- files/load.rs:173 starting colour: with.infrared && dcp.is_none() -> unchanged (main's line; the look is never on under a profile now).
- source_ref_plain (cache.rs:508) and both of its SourceRef::File fills: decodes_infrared(.., wanted.is_some()) -> infrared = uses_infrared (main), infrared_photo = infrared_photo.
- origin_ref_of (cache.rs:653): infrared = uses_infrared -> same, plus infrared_photo.
- SourceRef::load_source (source.rs): passes both into RawDecode and DecodedSource; the refusal `*infrared && camera_profile.is_none() && !raw` -> main's `*infrared && !raw`.
- infrared_fits (cache.rs) used by source_facts, decoded_fits, cached_source_stands_in and cache_source (session.rs:805): profile-dependent single compare -> a.infrared == uses_infrared && a.infrared_photo == infrared_photo, no profile or proxy test.
- frame_reads store rule (session.rs:1141): decodes_infrared on each side with its profile -> infrared_photo(p) == infrared_photo(q) (the look is already in `learns`).
- source_identity (quick.rs): same rule, written with infrared_photo: the tag is added only where the stored choice is on and the look is off, so no key of any photo differs from d8, and none of a photo that is not infrared under a profile differs from main.
- track_decode_change (lib.rs:1582): uses_infrared -> unchanged, on purpose: it decides which pixels and measurements an edit supersedes, and the stored choice under a profile changes neither; a cached source with the other choice is refused by infrared_fits.
- Negative scans: ScanInputs.infrared = d.infrared (unchanged from d8; the profile id is in ScanInputs too, so it holds both facts); the scan source (negative_read.rs:231) decodes_infrared -> infrared = uses_infrared, infrared_photo = infrared_photo. Failed-scan identity is the pixel fingerprint, unchanged.
- Import Auto reads (auto_read.rs): decode_infrared(.., profile) -> infrared_decode gives (look, stored); ask_look compares the pair; stores_infrared (Copy as DNG) -> infrared_of(.., true), the same value.
- Smart previews: PreviewPath records infrared_photo and stamps it on a loaded proxy, as it already stamps infrared (smart.rs:230), so a proxy stands in for its photo by the same plain compare; original_only (previews.rs:1357) keeps both fields and drops the profile, so the field is not read; encode_smart checks the look only (unchanged).
- Web worker job (wire.rs:171-176): File arm `*infrared && camera_profile.is_none()` -> main's `*infrared`; Loaded and Fit arms unchanged and now correct (they carry the look). Worker decode: RawDecode infrared_photo false (no profile there, not read).
- Web inline loader (store.rs:152): `infrared && dcp.is_none()` -> main's `RawDecode { dcp: None, ..with }`.
- DNG writers' neutral colour: Convert to DNG neutral_dng_colour (convert.rs:551) and Export as DNG (prepare.rs:417) decodes_infrared(.., true) -> infrared_photo (the same value); import Copy as DNG via stores_infrared (same value).
- Photo Merge (merge.rs:218): reads no infrared field; unchanged (follow-up below).
- presets.rs:264, lib.rs:594, cmd/develop.rs: read DevelopSettings.infrared (the stored setting), not a decode field; not affected.
- decodes_infrared is removed.

Neighbour list
- Every SourceRef::File and DecodedSource constructor (engine, web, app tests): changed (new field, false where no photo is involved).
- Caches and keys: decoded-source cache (infrared_fits) changed; source_identity same keys as d8; decoder_key, RENDER_CACHE_VERSION 106 and smart-preview file identity unchanged; web worker cache key (wire.rs:275) = the look, as on main.
- Stored data: neither field is persisted or serialized (RawDecode, SourceRef, DecodedSource derive no serde); catalogs, sidecars and presets store only DevelopSettings.infrared, read as before. Web jobs: WireJob is unchanged.
- Undo/redo, photo switch, copy/paste, sync, presets: go through DevelopSettings; the fields are derived per read. Covered by the table test (a read with other settings).
- CLI, control channel, MCP: same session code. Covered.
- GPU: reads the decoded source, not these fields. Not affected.
- A failed or stopped decode: nothing is stored; unchanged.

What changed (one commit on claude/6941-d8)
crates/engine: media/quick.rs (infrared_photo, decodes_infrared removed), media/source.rs (field on RawDecode, SourceRef::File, DecodedSource; main's refusal back), media/cache.rs, media/session.rs, smart.rs, cmd/previews.rs, cmd/convert.rs, export/prepare.rs, files/load.rs, import/auto_read.rs, import/negative_read.rs, tests. apps/lightcraft-web: wire.rs and store.rs back to main's code, test rewritten. apps/lightcraft: test constructor. docs/camera-preview-colour.md names the new field.

Tests
- New: thumbnail_hash_tests::the_infrared_look_and_the_stored_choice_reach_each_reader_as_their_own_facts, a table over profile (none, with its own tone curve, without one) x stored choice (on, off), the look following from them: the decode's two fields, pixels (infrared only with the look), reported kept tone (lifted only for a stored choice under a profile without a curve), a read with the other choice not replacing the cached decode, decoded_fits and source_ref reuse only for the photo's own choice, and another source identity. The stub decoder asserts it never gets the look with a profile.
- Rewritten: wire::a_job_sends_the_infrared_look_and_not_the_stored_choice (File, Loaded and Fit sources, with and without a profile, each holding the stored choice: the job sends the look only).
- Updated to the new field: the_stored_infrared_choice_reaches_a_decode_under_an_imported_camera_profile, a_read_with_another_infrared_choice_under_the_profile_leaves_the_photos_cached_decode.
- Without the change: the new tests don't compile at d8 (no infrared_photo field); the half-right runs below stand in for the revert.
- Half-right versions (each run against `cargo test -p lightcraft-engine --lib -- infrared`):
  H1 infrared_fits compares the look only: fails (the new table, a_read_with_another_infrared_choice..., the_stored_infrared_choice_reaches...).
  H2 frame_reads store rule without the stored-choice equality: fails (the table, a_read_with_another_infrared_choice...).
  H3 the stored choice recorded only when a profile is attached (the review's variant without changing the comparers): fails (the table, infrared_jobs_use_the_requested_raw_source).
  H4 a smart preview not stamped with the stored choice: passed the infrared filter at first, so cmd::previews infrared_smart_previews_keep_separate_pixels_from_stock now also asserts the proxy fits its photo (decoded_fits); with that, H4 fails.
  H5 the look set under no profile from the stored choice (on while a selected profile is no longer imported): fails (the_stored_infrared_choice_reaches...).
  H6 source_identity without the kept-tone tag: fails (the table, the_stored_infrared_choice_reaches...).
  Web: the rewritten wire test fails if any of the three arms sends infrared_photo (read; not run reverted).
- Not caught by a test: files/load.rs:144 reading with.infrared instead of with.infrared_photo. That line is one argument checked by reading; the fit it feeds is tested (camera_preview an_infrared_photos_kept_tone_is_fitted_without_a_typical_cameras_colour), and no synthetic raw reaches the kept-tone fit through the whole decoder without a real file.

Regression pass (whole diff; inputs whose result differs)
Against d8 for this commit:
- Infrared photo, no profile: same decode, same keys (both fields on).
- Stored choice under an attached profile: same decode and kept tone; the web Loaded/Fit job now sends no infrared look (the fix); the inline web loader and File arm the same as d8.
- Stored choice with a profile selected that is no longer imported: same decode (no profile, no look); a cached source or a frame_reads read made for the other stored choice no longer stands in or is stored, and an import look with another stored choice under such a profile gets its own Auto read. Same pixels: a needless decode in a rare case, consistent with source_identity, which already gave it another key at d8.
- Offline smart preview of such photos: stands in as at d8.
Against main for photos that are not infrared: infrared_photo is false on every side, every condition reads as main's, no key changes; the PR's own intended differences are unchanged from the d6-d8 reviews' lists (typical camera colour, DNG writers' colour, source and cache keys under an imported profile, frame_reads, probe_legacy_dng, auto_read, negative_read, Convert to DNG writing a new DNG beside an older neutral one).
Outside reader's pass: no work on the UI thread, no messages, nothing saved and read elsewhere (the fields are derived per read, from one helper or the import reader's equivalent), no delayed cleanup, background jobs or fixed waits; the table test is synchronous.

Checks
Run at 5169a3770, RUST_TEST_THREADS=2:
- cargo fmt --check (engine, web, app) and git diff --check: clean.
- cargo clippy -p lightcraft-engine -p lightcraft-web --lib --tests -- -D warnings: clean.
- cargo test -p lightcraft-engine --lib -- infrared camera_preview convert dng import::job negative thumbnail_hash media: 537 passed, 1 ignored.
- cargo test -p lightcraft-web --lib: 91 passed.
- cargo check -p lightcraft --tests (a test constructor changed): clean.
- cargo xtask wasm: passes (after installing the wasm32 target here); its warnings are all in files this PR doesn't touch.
- Half-right runs as listed under Tests.
Not run: full engine and web suites, integration tests, ui-egui, mcp, cargo xtask ci (full or --quick), a real-raw corpus check, the app with an imported profile on screen.

Follow-ups (unchanged)
- Needless re-decode when the stored choice changes under a profile with its own tone curve, or one no longer imported (source_identity, infrared_fits): same pixels and tone, cost only. Avoiding it needs the profile's curve in every comparison, the coupling this commit removes.
- merge.rs:218 still uses starting_colour_tags (neutral false); main refuses merges of infrared photos.
- restores_dng can run two restore+encode+decode passes on a DNG that matches neither colour (import probe only).

Draft PR body (final state)
Part of #2307

## What

A raw whose camera JPEG is grey (shot in a monochrome picture style, or a colour scene almost without colour) teaches the camera look no colour. When LightCraft has neither a camera profile nor measured colour for that model, such a photo started from the neutral fallback, which takes camera RGB as sRGB, and opened with about half the colour of the same body's photos shot in colour.

It now starts from a typical camera's colour (`spectral::typical`: the mean of the spectral table's rows under Illuminant A and D65), with the tone curve still fitted to its grey JPEG. On the files measured, chroma is 0.88 to 1.24 of the same photo shot in colour, where it was 0.42 to 0.60. It is approximate; a profile made with `lightcraft-cli calibrate` fits a camera's own colour.

## When it applies

The colour is chosen in one place (`starting_colour_at`), which the loupe, thumbnails, import and every DNG writer reach. The typical camera stands in only when all of these hold:
- the camera JPEG is black and white: every pixel but one in a thousand has its channels within 0.002 of each other (`mono::Grey`). A nearly black JPEG (a dark or pushed frame) can't show whether it was shot in colour and keeps the fallback; a low-key black-and-white frame with enough lit grey takes the typical camera;
- the model has no camera profile and no measured matrices;
- the file names its as-shot white (`names_as_shot_white`). Raws whose samples already carry the camera's white balance (medium and small size raws with unit multipliers) name none and keep the fallback and their As Shot;
- the photo is not marked infrared.

Photos whose JPEG has colour render as before.

## Infrared photos

An infrared photo keeps the neutral fallback, as before. Under an imported camera profile, which turns the infrared look off, the photo's stored infrared choice still matters: a profile without its own tone curve keeps the tone fitted to the camera JPEG, and for an infrared photo that tone is fitted on its own colour, never a typical camera's. The decode carries the infrared look (`infrared`, as before) and the stored choice (`infrared_photo`) as two separate facts. Only the kept-tone fit reads the stored choice, and every cache check compares each fact by plain equality. Under a profile the choice changes only the tone the source reports, not its pixels, so a read with settings whose stored choice differs, such as a preset's preview, doesn't replace the photo's cached decode, and failed negative measurements are kept when the choice changes. The stored choice is part of the source's cache identity only where the infrared look doesn't already imply it, so no existing key changes.

## DNGs

Convert to DNG, Export as DNG and import Copy as DNG write the colour tags the photo opens with: a typical camera's for the photos above, the neutral fallback's for a photo or same-file virtual copy that stores the infrared choice (also under a profile). The infrared look itself is still refused by Convert and Export. Convert to DNG reuses an existing DNG only when it is the same image as this conversion's, as on main, with one read and one encode per raw. Converting such a raw to DNG again writes a second DNG in the new colour beside the one converted before, which is left as it was. Import's check of an earlier Copy as DNG accepts either colour, since both are that raw's own conversion, still compared tag by tag and sample by sample.

## Caches

`RENDER_CACHE_VERSION` is 106, so thumbnails of the affected photos are rendered again.

## Docs

`docs/camera-preview-colour.md` describes the choice and the measurements; What's New has an entry.

## Tests

- camera_preview: grey JPEG of an unmeasured model is more colourful than the fallback; no as-shot white, infrared, nearly black and pre-balanced layouts keep the fallback and their As Shot; low-key black-and-white frames take the typical camera; an infrared photo's kept tone is fitted without a typical camera's colour; an infrared photo's DNG colour is the fallback's.
- media: a table over camera profile (none, with its own tone curve, without one) and stored choice for the decode's facts, pixels, reported tone, cached-decode reuse and source identity; the web worker job sends only the infrared look.
- convert, export, import: DNG colour for infrared and other photos, reuse only of a DNG that develops as the photo does, and import's check of older Copy as DNG files.

Checks run: fmt, clippy -D warnings (engine, web), engine tests for infrared, camera_preview, convert, dng, import::job, negative, thumbnail_hash and media, web lib tests, the wasm check. Not run: full suites, integration tests, ui-egui, mcp, cargo xtask ci.

