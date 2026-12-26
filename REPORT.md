# 6942-d5

Branch claude/6942-d5, head 6384dcbb0d55e22551b0af55939ab7b7155273dd, base 3f20bc2cb10e4a77a0c90f19e6887d77b4af16d1 (the PR head, fix/issue-4790), plus one commit. No merge of main.

## Findings

PRRT_kwDOU1ac_M7JK9UO (cropped HEIF): valid. craft-heif decodes the primary to 16-bit RGB(A) at its coded size (ycc::to_rgb16), and only then crops it to the declared size and applies clap/irot/imir. Admission priced only the displayed size that read_size reports. Fix: new lightcraft_codecs::decode_canvas_bytes (coded_width x coded_height x 3 or 4 channels x 2 bytes, from craft_heif::probe; None for other formats and in builds without HEIF). Admission reads a HEIF as the new Reads::Coded(canvas), and its floor is max(displayed px x 12, canvas). This is a true floor: that buffer is always allocated, and to_declared refuses a smaller canvas. The thumbnail fallback in load.rs is unchanged and keeps its own bound (image_copy_pixels). An uncropped HEIF keeps its old price, because 12 B/px is more than 6 or 8.

PRRT_kwDOU1ac_M7JLDKV (opcode normalization): valid. With list 1 or 2, RawImage::bin calls normalized(). That holds a float copy of the active area for the whole binning, and with list 1 it also holds a float copy of the whole sensor while that copy is made. Fix: raw_header carries Normalizes { area, sensor } into Reads::Raw, only when the file has list 1 or 2. The floor is mosaic + max(normalized area + binned picture and mask, list 1 only: sensor copy + area copy). Without lists the floor is the same as before (crop-based for binned). Same mistake in the rest of the PR: the whole development (take_develop_balanced_masked, then craft-develop's normalized) also makes list 1's sensor copy. That path now takes the max with the list-1 peak. I did not add the area copy to its active x 12 term, because that term is not always a floor (see follow-up 1), and adding to it could refuse a file that loads today.

## Tests (each fails with the fix reverted, passes with it)
- engine memory::admission::tests::a_binned_raw_with_opcode_lists_is_priced_with_its_normalized_copy: 400x300 Bayer DNGs with a 100x75 crop, with no list, list 2 and list 1. Checks that the plain file keeps its crop price, that list 2 adds at least the area copy, that list 1 adds at least sensor + area, and that a ceiling between them loads the plain preview and refuses the listed ones with a memory error (all three load under an unknown ceiling). Reverted: fails at admission.rs:497.
- engine memory::admission::tests::a_cropped_heic_is_priced_at_its_coded_canvas: 256x192 coded, clap 64x48. Only the displayed picture fits the ceiling, so the full load is refused with "memory". The uncropped file keeps 256x192x12, and the file loads at 64 px under an unknown ceiling. Reverted: fails at admission.rs:685.
- codecs heif::tests::the_decode_canvas_is_the_coded_picture (heif feature): a new API, so it can't run without the change.

## Checks
Run, all passing: cargo fmt --all --check. cargo clippy -p lightcraft-engine -p lightcraft-codecs --features lightcraft-codecs/heif --lib --tests -D warnings. cargo clippy -p lightcraft-codecs --lib --tests -D warnings (no heif). Engine lib tests with heif (RUST_TEST_THREADS=2) under the filters memory:: (53), heic (12), binned, reduced, admit and opcode. Codecs lib tests under heif (6). cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-codecs. The final amend changed only a module doc comment and was followed by cargo check and fmt.
Not run: the full engine and ui-egui suites, cargo xtask ci, the CLI/MCP e2e tests and the GPU tests.

## Replies
PRRT_kwDOU1ac_M7JK9UO: Fixed. A HEIF is now priced at least at its coded canvas: 16-bit RGB(A) at the coded size from craft_heif::probe, through the new lightcraft_codecs::decode_canvas_bytes. The thumbnail fallback keeps its own bound, and a new test covers a file where only the cropped size fits.
PRRT_kwDOU1ac_M7JLDKV: Fixed. When a raw has opcode list 1 or 2, admission now counts the normalized float copy of its active area that the binning reads, and for list 1 the float copy of the whole sensor held while that copy is made (the whole development takes that peak as well). A raw without the lists keeps its crop-based price.
REVIEW: Both new threads are fixed in one commit on top of 3f20bc2, with a test for each that fails without the fix. Nothing that loads today is refused: every term added is a buffer the decoder always allocates.

## PR body: sentences to add
- "A cropped HEIF is priced at least at the canvas it is decoded on at its coded size, before its crop (new `lightcraft_codecs::decode_canvas_bytes`); its thumbnail fallback keeps its own bound."
- "A raw with DNG opcode list 1 or 2 is priced with the float copies its normalization holds: the active area, which a binning reads, and for list 1 the whole sensor while it is applied."

## Follow-ups
1. crates/engine/src/memory/admission.rs decode_floor, Reads::Raw binned None (active x 12), and the merge/plan.rs PhotoSize::of_raw comment that says there is no AHD window: at the pinned craft-libs, craft-develop's develop_full uses demosaic::ahd_window for a Bayer raw demosaiced with AHD that has no list 3. It demosaics only the default crop. A full-size load (max_edge > 600) of a Bayer raw whose default crop is much smaller than its active area is therefore priced above what it holds, and on a tight ceiling it could be refused although it loads today. Scenario: a DNG with a 100 MP active area and a 25 MP default crop, opened at full size where the ceiling is between the two prices.
2. AVIF has the same crop-vs-canvas gap: crates/codecs/src/avif_decode.rs:42 says probe_size reports the clap size while the decoder builds the stored canvas. There is no cheap stored-size probe in craft-image-codecs yet, so admission still prices the displayed size. This belongs in craft-libs, not this PR.
