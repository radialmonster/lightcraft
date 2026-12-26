# review-6941-d1

Reviewed: last commit of claude/6941-d1, f2381a6dcc3f09d53beddf38f170b6093382b584, against its parent 5e574c5955 (PR #6941 head).

Verdict: NOT CLEAN

The lint fix (P1/thread 1) and the infrared kept-tone plumbing (P2/thread 2) are settled. Every decode built for the loupe, thumbnails, previews, import Auto, negative scans and Auto white balance now uses media::decodes_infrared under the loaded profile. Every matcher (source_facts, decoded_fits, cached_source_stands_in, Session::cache_source) goes through cache::infrared_fits. Smart previews (origin_ref_of, PreviewPath, encode_smart) keep uses_infrared on both sides, and their from_proxy sources are matched on uses_infrared, so no cached source is refused forever and none is reused wrongly. Photos that are not infrared, or that have no loaded imported profile, decode and key exactly as before (decodes_infrared falls back to uses_infrared, and source_identity adds its tag only for a stored infrared choice under a dcp id). The web worker is unaffected because a wasm session loads no camera profiles. No cache or look version needs to change for this commit: the PR's own bump (look 42, render cache 106) already invalidates everything on disk from main, and the new source_identity tag only changes in-memory keys.

Findings
1. Medium. The M/S fix does not cover Canon sRAW and mRAW CR2 files, which repeats thread 3 for a second decoder (crates/raw/src/convert.rs:146).
   samples_carry_white_balance requires RawFormat::Arw. craft-raw at ef61dfc (crates/raw/src/cr2/sraw.rs, RawImage near line 392) delivers sRAW and mRAW the same way: cpp 3, cfa None, and wb_multipliers Some([1;3]), with the comment "the camera's white balance is already applied, as in Sony's linear YCbCr". It does not even set balanced_with.
   Scenario: an sRAW CR2 from a body that is not in spectral_table.rs (EOS 60D, 6D or 50D), shot with the Monochrome picture style. Cr2 is in file_local_look, so matrix_is_fallback holds, monochrome passes and names_as_shot_white is true on the unit multipliers. The photo takes the typical camera, and its As Shot is read from unit multipliers through borrowed matrices. That is the wrong As Shot, and the shifted custom white balance edits, that thread 3 reported.
   Fix: decide on the sample layout, not the vendor: cpp == 3, no CFA, unit multipliers, whatever the format. Add a CR2 case to raws_whose_samples_carry_the_white_balance_keep_the_fallback_and_their_as_shot. Update the docs and What's New wording ("Sony's M and S size raws") to match.
   I reached this by reading and did not run a test.
2. Low. The DNG writers still treat a stored infrared choice under an imported profile as not infrared (crates/engine/src/export/prepare.rs:413, crates/engine/src/cmd/convert.rs:91, crates/engine/src/import/job.rs:1440).
   The PR's Copy as DNG neutral colour keys on uses_infrared and develops_infrared, which are false whenever a dcp id is selected. Convert to DNG and Export as DNG always pass false.
   Scenario: an infrared raw with a stored infrared choice, a grey camera JPEG, an unmeasured body and a curve-less imported profile. After this commit the loupe treats it as infrared: kept tone on its own colour, never the typical camera. Convert to DNG, Export as DNG and import Copy as DNG, however, write typical-camera colour tags into a durable file. That contradicts the new RawDecode::infrared doc ("never a typical camera's") and the PR text that the choice reaches every decode.
   Fix: keep the refusals on uses_infrared. Choose the DNG's colour with the stored choice (decodes_infrared(p, d, true) and its AutoReader equivalent), or state in the body that DNGs are excluded.
3. Low. A lit black-and-white low-key frame now loses the typical camera (crates/engine/src/camera_preview/mono.rs:33).
   nearly_black treats a JPEG as indeterminate when 90 % of its pixels are below luminance 0.015. monochrome already allows at most 0.1 % coloured pixels, so a colour frame passes as grey only when almost every pixel is near black.
   Scenario: a black-and-white night shot with 5-10 % lit grey areas. It has thousands of bright, colourless pixels that prove it is black and white, yet it keeps the neutral fallback (it took the typical camera at the parent).
   Fix: call a JPEG indeterminate only when too few pixels are bright enough to show colour, for example fewer than 256 pixels above a small luminance. The thread 4 text ("some pixels clearly above black") asked for that.

Nits
- crates/engine/src/media/session.rs:1138 and crates/engine/src/lib.rs:1582 still compare uses_infrared. A read with the other infrared choice under a loaded profile counts as the photo's own (stores), and an infrared toggle under a profile drops no sources. infrared_fits refuses the mismatched sources, so this only costs memory or an extra decode, not wrong pixels.
- source_identity adds "infrared-kept-tone" while a selected dcp id is not loaded, although that decode gets no infrared. This is only over-keying and is consistent on both sides.
- The new test's comment says "a mosaic sensor's file" (camera_preview/tests.rs, second case of raws_whose_samples_carry...), but jpeg_raw builds cpp 3 without a CFA, so only the multipliers differ.
- The keying is wider than needed: when the profile has a tone curve, or the file has its own DNG tone curve, the infrared choice changes the source tag and costs a re-decode on toggle with no visible change.

Replies and PR text
- Thread 1 (dead code): true. Both wrappers are #[cfg(test)] and the docs moved.
- Thread 2 (kept tone): true for the loupe, thumbnails, import and scans. Not true for the DNG writers (finding 2). "for the loupe, thumbnails, import and negative scans alike" in the draft body is accurate as worded.
- Thread 3 (M/S): true for ARW, incomplete for Canon sRAW and mRAW (finding 1). The draft body's "Sony's M and S size ARWs" names only one of the two decoders that deliver pre-balanced samples.
- Thread 4 (nearly black): code and text agree. The threshold is broader than needed (finding 3).
- "Look version 42 and render cache version 106 stay": correct. A clash with #7013 needs only the next number.

Follow-ups (out of scope)
- crates/engine/src/merge.rs:218: the merged DNG colour comes from starting_colour_tags, which is not infrared-aware. This was already noted by the author.
- crates/raw/src/convert.rs:122 drops craft-raw's balanced_with. Carrying a "samples pre-balanced" mark from the decoder (set for both ARW YCbCr and CR2 sRAW) would replace the layout guess.

Checks
- Run: reading of the full diff and of every caller of uses_infrared, decodes_infrared, infrared_fits, source_identity and RawDecode.infrared, including apps/lightcraft-web wire.rs, smart.rs, previews.rs, export, convert, import and negative_read. craft-raw ef61dfc arw.rs and cr2/sraw.rs. cargo fmt --all -- --check: clean. git diff --check: clean, no CRLF, no scratch files, no other vendors' product names in new prose.
- Not run: clippy, the engine and raw lib tests, the revert-and-run of the new tests, the wasm check, and a test for finding 1 (no build, by the brief's read-first rule).
