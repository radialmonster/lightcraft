Branch claude/6941-d7, head 2d4cd420c, base 5e24387f4 (claude/6941-d6); one commit, no merge of main.

Root cause (d6 review finding 1)
Convert to DNG reuses a DNG beside the raw only when it decodes to exactly what a new conversion gives (find_same_dng -> same_dng_image, which compares the colour tags). This PR gives a raw without measured colour, with a grey camera JPEG, a typical camera's colour tags instead of the neutral fallback. A DNG converted before the change (Convert, then Undo, which keeps the file) holds the neutral tags, so it no longer matched and a second file, shot-2.dng, was written. The import probe already accepted both colours (restores_dng); Convert did not. Deeper look: the two places each had their own idea of which colours an earlier conversion may hold; that is now one rule.

What changed
- cmd/convert.rs: conversion_colours(neutral) is the shared rule: the colour a conversion writes now first, then (for a photo that isn't infrared) the neutral fallback every conversion wrote before typical camera colour. An infrared photo keeps only the neutral colour, so it never takes a DNG in a typical camera's colour.
- write_or_find_dng: when the first comparison finds nothing and a file of the raw's DNG names is there (has_other_dng), it reads the raw again, stops if its hash changed, encodes the neutral colour and looks again. A match is reused as it is; otherwise the first encode is written as before. Redo's proof (DngImage) is the reused file's own image.
- encode_verified_dng is split so the decode step is separate (encode_verified_raw); write_or_find_dng_for passes a read closure, which the test replaces.
- import/job.rs restores_dng uses conversion_colours(false). Same result as before (false, then true).
- Web nit: store.rs loader and wire.rs from_job drop the camera profile and now send infrared only when there was no profile (infrared && dcp.is_none() / camera_profile.is_none()). That equals decodes_infrared(.., false): under a dcp: profile uses_infrared is false.

Colour of the reused file afterwards: the neutral fallback's tags, unchanged. The file is reused as it is, not rewritten. That is right for the photo: it is the person's own earlier conversion of the same raw data, it opens as it did when they made it (a DNG's own matrices are used, nothing is refitted), and the alternative was a second, near-identical file beside it. It matches what the import probe already does for a record that points at such a DNG. A new conversion with no earlier file still gets the typical camera's colour.

Neighbour list
- find_same_dng / same_dng_image (Convert reuse): changed.
- import/job.rs probe_legacy_dng / restores_dng (re-import, record repair): changed to the shared rule, same result.
- Redo after convert (check_dng_redo, ConversionProof.image): covered; the stored image is the reused file's, tested.
- SetDngOrigin and later "is this photo converted" checks (convert.rs ~854): not affected, byte hashes of the file actually used.
- Copy as DNG on import (import/commit.rs write_dng_with): not affected, it writes a new file and looks up nothing.
- Export as DNG (export/prepare.rs:656): not affected, always writes a new file.
- Photo Merge (merge.rs:218): not affected, writes a new DNG; its starting_colour_tags stays a follow-up.
- Smart Previews, re-import of duplicates: not affected, keyed on photo / file bytes, not colour tags.
- Sidecars: not affected; reuse already never rewrites the file, the metadata isn't compared.
- Web loader and worker wire: changed (nit 1).
- Stop or failure part way: a failed second read or encode falls back to writing the new file, as before; nothing is committed before the batch's final check.

Tests
- convert::tests::converting_again_reuses_a_dng_converted_before_typical_camera_colour: the neutral DNG beside the raw is reused (and Redo's image is that file's); a neutral DNG of another picture and one with another white level are not; this version's DNG is still reused with one read; an infrared photo reuses its own neutral DNG and never a typical one; no DNG beside the raw means one read; a raw whose hash changes between reads does not take the older file.
  Fails with the fix reverted (loop removed). Half-right versions tried, each fails: no hash re-check; no "a DNG is there" check (extra read); infrared photos also allowed the typical colour; returning the typical encode's image for a reused neutral file.
- web wire::tests::a_file_job_under_a_camera_profile_sends_no_infrared_look: fails with the wire.rs change reverted. The store.rs loader change has no test of its own (one expression, unreachable today since the web can't import profiles).

Checks run (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-engine --lib: convert 71, dng 101, import::job 9, infrared 19, all pass.
- cargo test -p lightcraft-web --lib, filtered: a_file_job_under_a_camera_profile, the_web_loader, worker_reads_originals: pass.
- cargo clippy -D warnings --lib --tests: lightcraft-engine and lightcraft-web clean.
- cargo fmt --check (engine, web), git diff --check: clean.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-web: builds (warnings only in files this commit doesn't touch). cargo xtask wasm failed first because the container restart removed the wasm target; after reinstalling it only the two changed crates were checked.
Not run: full engine and web lib suites, integration tests, ui-egui, mcp, cargo xtask ci, real-raw corpus.

Follow-ups (unchanged)
- Needless re-decode under a profile with its own tone curve or no longer imported: quick.rs:225 (source_identity), cache.rs:702 (infrared_fits).
- merge.rs:218 still uses starting_colour_tags (neutral false).
- restores_dng can run two restore+encode+decode passes on a DNG that matches neither colour (import probe only).

PRRT_kwDOU1ac_M7JLUOa: Correction: under a profile the stored infrared choice doesn't change the decoded pixels, only the kept tone the source reports (camera_tone). So the fix is the store rule alone: frame_reads doesn't let a read with another stored choice replace the photo's cached decode. Failed negative measurements are kept when the choice changes, since the pixels they measured are the same.
REVIEW (d6 and d7): d6 removed kept_tone_changed and rebuilt the fixture to match the decoder (same pixels, another camera_tone). d7 fixes finding 1: Convert to DNG now reuses a DNG converted before typical camera colour, through one rule shared with the import probe, with the second encode only when the first found nothing and a DNG is there; and the web loader and worker send no infrared look where they drop the profile. The two re-decodes stay follow-ups.

PR body. Add after the sentence on Convert, Copy and Export colour:
"Converting a raw again reuses a DNG converted before this change, which holds the neutral colour, as importing already accepts it; the file is reused as it is, so it opens as it did."
And keep the d6 sentence: "Under a profile the choice changes only the tone the source reports, not its pixels, so a read with settings whose stored choice differs, such as a preset's preview, doesn't replace the photo's cached decode."
