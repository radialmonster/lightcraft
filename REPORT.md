# 6942-d7

Branch claude/6942-d7, head e4d699da26354fd8b8187ff3ab235cba17655b04, base e868aef8d2c80fa263adf1fcd38a7ef36dfdae46 (claude/6942-d6), plus one commit. No merge of main. Upstream PR threads could not be read from this session (no GitHub access to storytold/lightcraft), so the reply lines below are drafted from the d6 review and report.

## Root causes and what changed

1. PEF without crop tags decoded twice (review finding 1). At d6 a header read (craft_raw::probe_info, through probe_mosaic) ran before every raw decode except ERF/MEF. In the pinned craft-raw, several formats' header reads unpack samples, so the header read itself held what it was meant to guard and the decode did the work again. Rule taken, no list of formats: no header is read before a raw's decode for any format. The raw is decoded once with the decoder's own sample cap (craft_raw::Limits::max_samples) set to what the ceiling holds at 2 B a sample (new lightcraft_raw::decode_within, Ceiling::raw_samples). Each decoder counts what its header declares against the cap before it unpacks samples. A RawError::Limit under a cap the ceiling lowered becomes a memory error that names memory (admission::samples_refused). What is developed is admitted afterwards from what was decoded, as at d6. probe_mosaic, MosaicSize, admit_mosaic, header_unpacks_samples and Reads::Mosaic are gone. The cap is lower than the decoder's own limit (2^30 samples) only under a ceiling below about 2.1 GB. Above that, nothing changes before the decode.
2. Cropped AVIF priced at its displayed size (finding 2). The AVIF decoder (craft-image-codecs avif_decode.rs decode_with_depth) builds `Canvas::new(w, h)` of u16 samples at the primary item's stored size (ispe, or a grid's header) before any picture is decoded. It applies clap and turns afterwards. lightcraft_codecs::decode_canvas_bytes now gives that canvas for AVIF too (stored w × h × 3 channels × 2 B), read by a small container reader (avif_decode::stored_size: meta, pitm, iinf, iprp/ipco/ipma, hostile-input safe, no indexing). It counts 3 channels, a floor (an alpha plane adds a fourth). A grid primary returns None and is priced at its displayed size, still a floor. Admission already takes max(picture × 12, canvas) for Reads::Coded.
3. JPEG `!cms` (finding 3). Dropped from the fitted filter in jpeg::buffers. A profile the CMS converts whole is converted fitted when the CMS can't be built (convert.rs rgb_or_gray falls through with `preview`). The fitted picture is therefore the lower of the two ways and a floor either way. Docs of jpeg_decode_buffers and fitted_while_converted corrected.
4. Nits.
   - CFA reduced copy: no code change. The nit's case can't occur. craft-raw dng.rs reduced_ifd keeps only LinearRaw copies (photometric LINEAR_RAW, so no CFA). can_bin needs a CFA and the AHD window needs Bayer, so a copy is always developed whole. cpp is 1 to 4 (validate_image_layout), so a copy holds at least 2 B + 12 B / 4 = 5 B a sample. COPY_SAMPLE_BYTES' comment now gives that proof instead of the bare claim.
   - plan.rs of_raw comment rewritten: merges plan with the whole active area, and admission takes the AHD window into account.
   - What's New: "unless its samples alone can't fit" added. The reply wording is below.
5. Price-term pass (item 5): written below. No term was found that is not a floor, so none was removed.

## Every format's header read in the pinned craft-raw (ef61dfc), and its sample cap

Q1 is "does the header read (Mode::Header, probe_info) touch samples". Q2 is "is the cap checked before the sample buffer is allocated in a full decode".

- DNG (dng.rs, tiffraw.rs read_image_in).
  - Q1: no samples. It reads chunk tables and the first chunk's lossless-JPEG header; JPEG XL codestream headers only.
  - Q2: check_image counts w×h×cpp first (tiffraw.rs:36). Interleaved DNGs then hold a second full buffer (dng.rs:83).
- Hasselblad/CfaTiff: as DNG.
- CRW: passes the cap to craft_crw (crw.rs:32). craft_crw itself was not audited.
- Kodak DCS: Q1 no (lossless-JPEG header only). Q2: w×h checked (kodak.rs:68).
- MRW: Q1 no. Q2: w×h checked (mrw.rs:127).
- ERF, MEF: Q1 yes, the whole sensor is unpacked for the white level (erf.rs:106, mef.rs:104). Q2: w×h checked first (erf.rs:79, mef.rs:71).
- CR2: Q1 no (frame header only). Q2: checked (cr2.rs:252-256), but over the cap it returns Corrupt, not Limit; see follow-up 1. sRAW checks w×h×3 (sraw.rs:95).
- NEF/NRW: Q1 yes, the first min(128, h) rows at full width.
  - Compressed: Huffman-decoded through nefc::decode_rows (nef.rs:702), a w × 128 buffer.
  - Uncompressed: the strips of those rows (nef.rs:545).
  - Packed layouts: unpack_packed of 128 rows (nef.rs:726).
  - Small raw: no samples.
  - Q2: w×h checked first (nef.rs:693, :724, :809). The Coolpix CYGM RGB output and the deinterlace buffer are held only to the decoder's own 2^30 (coolpix.rs:99, :49).
- RW2: Q1 no. Q2: w×h checked (rw2.rs:588).
- RAF (also compressed): Q1 no. Q2: w×h checked (raf.rs:201, rafc.rs:63).
- ORF: Q1 yes, often the whole sensor.
  - A lossless stream is fully decoded in every mode (orf.rs:243).
  - The word16 layout is decoded for its bit depth (orf.rs:258).
  - Other layouts decode the whole sensor only when Exif has no CFAPattern (orf.rs:266/280/294).
  - Q2: w×h checked first (orf.rs:214).
- ARW: Q1 no, except ARW6, which entropy-decodes up to 8 lines per tile (arw6.rs:250-260; small).
  - Q2: YCbCr, quad tiles and compression 1 are checked. ARW2 one-byte (arw.rs:676), packed12 (:696) and ARW6 (arw6.rs:530) are held only to the decoder's own 2^30.
- CR3: Q1: no samples; it reads only coding parameters (QP maps, crx.rs:371). Q2: w×h checked (cr3.rs:206).
- PEF: Q1 yes, only without maker-note crop tags (0x0038/0x0039): pef.rs:180 `read = Mode::Full` decodes the whole sensor for dark_trimmed. With crop tags, no samples. Q2: w×h checked first (pef.rs:163).
- SRW: Q1 no. Q2: w×h checked (srw.rs:98).

Result: with the decode-once rule none of these header reads runs before the decode, so the list does not steer the code. Where the cap is not checked (ARW2, packed12, ARW6, Coolpix CYGM), samples are held as on main and the development is admitted after the decode. Refusing less before the decode is allowed by the aim.

## Neighbour list

- load_bytes_now, raw branch, the only caller of admission for raws: open, loupe, thumbnails, Smart Preview builds, export, CLI render, MCP, web worker. Changed: decode_within in place of admit_mosaic + decode.
- Reduced copy (decode_reduced_within with Ceiling::raw_copy_samples): not affected. It already used the decoder's cap; the price is unchanged and its comment now states the proof.
- Embedded-preview fallback (preview_reason): covered. A decode error other than a Limit under a lowered cap goes to it as on main. An unsupported variant whose decoder refuses before counting (the VC-5 DNG fixture) now gets its preview even when its samples couldn't fit. At d6 it was a memory error, so this is closer to main.
- ERF/MEF: covered by the general rule. The special case is removed.
- lightcraft_raw::probe_info / probe_geometry callers (import, merge planning PhotoSize::from_header, lens profiles): not affected. Import still reads headers as on main; merge planning still uses probe_geometry (an untagged PEF's geometry read there unpacks samples, as on main: follow-up 3).
- Image formats in admission header(): AVIF changed (Coded canvas). HEIF covered. JPEG changed (fitted floor). PNG, TIFF, WebP, PSD, GIF, BMP, JXL: not affected.
- decode_canvas_bytes callers: admission header() only.
- AVIF decode itself, wasm (AVIF decode is native-only; canvas_bytes returns None where the decoder is absent): covered.
- CPU, GPU, web worker wire: admission runs before the pipeline. decode_within is pure Rust; the wasm check is below. Caches, catalog, sidecars, undo/redo, photo switches: nothing new is stored; a load error travels as before. A step that fails part way: a refused raw's samples are never unpacked, and unsaved edits are untouched.

## Tests (RUST_TEST_THREADS=2)

- engine files::tests::a_raw_is_read_once_and_its_samples_held_to_the_ceiling_by_its_decoder (new). A synthetic 320 × 288 PEF without crop tags, whose picture is found from its samples, and a DNG. Each is read once per load (a per-thread count of raw reads, lightcraft_raw::raw_reads_on_this_thread), at 96 px and full size. One sample under the ceiling: a memory error naming the samples, after one read. At exactly the samples: decoded, then the development's memory error.
  - Reverted with a header read before the decode (as d6): fails at tests.rs:1559 (read twice).
  - Half-right, no cap: fails at :1568 (the development's error, not the samples').
  - Half-right, cap without mapping Limit to memory: fails at :1568 (the decoder's limit error).
- engine files::tests::a_raw_that_cant_be_decoded_keeps_its_preview_where_it_couldnt_be_developed (changed). With no room even for the samples, the good raw is still a memory error. The unsupported VC-5 DNG now gets its preview, because its decoder refuses the variant before it counts the samples: main's answer.
- engine memory::admission::tests::a_cropped_avif_is_priced_at_its_stored_canvas (new). A hand-built AVIF container: stored 2048 × 1536, shown 64 × 48. Its floor is at least its canvas; an uncropped one keeps its picture's price. Under a ceiling between the two it is refused with a memory error before any decode; with room the decode runs (and fails: there is no picture data). Reverted (no AVIF canvas): fails at admission.rs:813.
- codecs avif_decode::tests::the_decode_canvas_of_a_cropped_avif_is_its_stored_picture (new, a real encoded 512 × 512 AVIF cropped to 16 × 16). Reverted: fails at avif_decode.rs:238.
- codecs it float_tiff::a_cms_profile_jpeg_is_priced_at_its_fitted_picture (new). An RGB mAB (LUT) profile that the CMS does convert, at a quarter size, prices the fitted picture. Reverted (`!cms` back): fails at float_tiff.rs:146 (picture 3072 = whole).
- raw convert::tests::a_decode_within_a_sample_cap_refuses_a_larger_file (replaces the probe_mosaic test): Limit one sample under, same data at the cap. This is a new API, so there is no reverted run.
- Half-right versions tried for item 2: none distinct (pricing displayed only = the revert). Item 3: the revert is the half-right version.

## Item 5: each price term, asked "can a photo that opens on main cost less?"

- Raw mosaic, 2 B × samples. RawData is u16 or f32. take_develop_balanced_masked moves the samples into craft and back, so they stay alive through the development. Floor. The sample count is max(developed px, sensor) from PhotoSize::of_raw. For a raw with non-square pixels the developed px can exceed the sensor. The total stays a floor there, because the stretch holds the crop's picture and the stretched one together (crop × 12 + px × 12 > the overstated mosaic). Kept, noted.
- Whole development, active × 12, or with the window active × 4 + crop × 12, whichever is lower: checked at d6 against craft-develop; the lower of two floors. Floor.
- Binned: normalized area × 4 (lists) + binned × 13. List 1: sensor + area, taken as max, not summed. Floor.
- Images: px × 12. Every non-JPEG decoder ends in convert::finish, which holds a full-size float picture before fitting (fitted conversion is JPEG-only). GIF at its logical screen. Floor.
- HEIF/AVIF: max(px × 12, coded/stored canvas). Floor.
- JPEG: samples + max(decoding, picture × 12), with picture fitted wherever the decoder may fit it (now also with a CMS profile). Floor.
- Copies: raw copy 5 B a sample (proof above); image thumbnail COPY_PIXEL_BYTES (unchanged from d6, as the HEIF thumbnail decode holds them). Floor.
- Raw samples before the decode: the decoder's own count (w×h, or ×cpp where it knows it) × 2 B, at most the true samples. Floor.

## Regression pass over the whole diff (inputs whose result differs from main)

1. A photo whose floor is over the ceiling: a memory error. For a raw: its samples by its decoder's cap before they are unpacked, its development after the decode. Main tried it and could abort.
2. Under a ceiling below about 2.1 GB, any RawError::Limit from a raw decode becomes the memory error. That includes the decoder's overflow guards on hostile dimensions and CRX allocation failures (try_reserve, which are memory too). On main a damaged file stopped by one of those guards showed its embedded preview; under such a ceiling it is now a memory error. Above that ceiling, nothing changes. Not asked for by the issue, but there is no way to tell the cap's Limit from the others without reading the header first (follow-up 2).
3. CR2 over the cap returns Corrupt, so a CR2 whose samples can't fit gets its embedded preview, not a memory error (follow-up 1). Main aborted there.
4. ARW2/packed12/ARW6 and Coolpix CYGM are not held to the cap: unchanged from main before the decode, development admitted after.
5. A raw that doesn't decode (damaged, unsupported): main's preview, also where its samples can't fit, as long as its decoder refuses before counting. d6 refused it.
6. An untagged PEF, an ORF, an ERF/MEF and NEFs: read once (d6 read some twice).
7. Cropped AVIF: refused where only its displayed picture fits. Main tried it.
8. JPEG with a CMS profile: priced lower than d6 (fitted). It opens where main opened it.
9. Unchanged from d6: merged DNG copy pricing, AHD window, unknown swap, FreeBSD swap, HEIF, JPEG markers, bin_factor, raster guards.

Cases checked just inside and outside: samples ± 1 (cap), canvas vs picture (AVIF), 96 px vs full size, a quarter size vs whole (JPEG).

Outside reader's pass over the final diff:
- The comments state facts. The decode_within doc says a few layouts are held only to the decoder's own limit.
- The new API names say what they do. raw_reads_on_this_thread is doc(hidden) and documented as being for tests.
- The test fixtures are original (PEF, AVIF boxes).
- No other vendors' names in new prose, commits or drafts. The existing "Lightroom's" in a raw doc line is not mine.
- No scratch files. The thread_local counter is const-initialized and saturating.
- No panic paths: the AVIF reader uses get / checked_add only.

## Checks

Run, passing:
- cargo fmt --all --check (after cargo fmt).
- cargo clippy -p lightcraft-engine -p lightcraft-codecs -p lightcraft-raw -p lightcraft-raster -p lightcraft-sysmem --lib --tests -D warnings.
- The same for engine, codecs and raw with --features lightcraft-codecs/heif.
- Lib tests: lightcraft-raw (132); lightcraft-codecs with heif (135); lightcraft-raster (69); lightcraft-sysmem (33, 1 ignored, pre-existing).
- Integration tests: lightcraft-codecs `it` with heif (81, 1 ignored).
- lightcraft-engine lib with heif, filters memory:: files:: merge:: preview heic: 708 passed, 2 ignored (pre-existing).
- Revert and half-right runs as listed.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-raw -p lightcraft-codecs: ok (its warnings are in files this change does not touch: preview/pool.rs, engine face_download.rs, devices.rs, disk_space.rs).

Not run:
- cargo xtask ci.
- The full engine and ui-egui suites.
- CLI/MCP e2e (including the ulimit tests).
- GPU tests.
- Anything on macOS, Windows or FreeBSD.
- craft_crw's header read and cap, which were not audited (external crate).
- Timing: no real PEF, NEF or ORF here. The read-once claim is proven by the read count, not by measured time.

## Follow-ups

1. craft-raw cr2.rs:256: a full decode over the cap returns Corrupt("bad CR2 frame size"), not Limit (the header read returns Limit). A CR2 whose samples can't fit under a small ceiling then shows its preview instead of a memory error. Fix in craft-libs: return Limit.
2. craft-raw: RawError::Limit mixes the sample cap with overflow guards and allocation failures. A distinct error for "over the caller's max_samples" would let the app map only that to memory. Scenario: a damaged CR3 in a 1 GB container shows a memory error instead of its preview.
3. craft-raw arw.rs:676, :696, arw6.rs:530, coolpix.rs:49/99: the caller's max_samples is not checked (only 2^30). In a small container such ARWs are held before admission can refuse them.
4. merge planning (PhotoSize::from_header → probe_geometry) still unpacks an untagged PEF's, an ORF's and an ERF/MEF's samples to plan a merge, as on main.
5. ORF header read decodes the whole sensor for lossless and word16 files (orf.rs:243, :258): every import probe pays a full decode.
6. From d6, unchanged: Windows reads the current commit limit, not what a system-managed page file can grow to.

## Replies

- Finding 1 (PEF decoded twice): Fixed. No header is read before a raw's decode any more, for any format, so a PEF without crop tags, an ERF, an MEF, an ORF and a NEF's first rows are each read once. The samples are held to the ceiling by the decoder's own sample cap, which counts what the header declares before it unpacks anything. A test counts the reads of a PEF without crop tags.
- Finding 2 (AVIF crop): Fixed. A cropped AVIF is priced at the canvas its decoder fills at its stored size, as a HEIF is. One whose shown picture fits but whose canvas doesn't is refused before it is decoded.
- Finding 3 (JPEG CMS): Fixed. The fitted picture is the price whether or not the profile needs the CMS, since that is the least either way holds.
- Nit, CFA reduced copy: The decoder keeps only linear (demosaiced) copies, which have no CFA, so none is binned. Each holds at least 2 B + 12 B / 4 a sample. The comment now says that.
- Nit, plan.rs comment: Fixed.
- Nit, missing clause: Fixed in What's New. Corrected d6 reply for finding 2: "A raw is decoded before its development is admitted. A damaged or unsupported raw gets its embedded preview with its notice, as on main, unless its samples alone can't fit. A raw that decodes but can't be developed is still a memory error, never its preview."
- Corrected d6 reply for the PEF/NEF cost (d6 item 12): "Every raw is now read once per load. The earlier 3% figure was for a NEF's row probe; a PEF without crop tags re-read its whole sensor, and that is fixed."

REVIEW: The three findings and three nits of the d6 review are addressed in one commit on e868aef8d, each fix with a test that fails without it (the CFA-copy nit needed no code change, only a corrected comment). No header is read before a raw's decode now. No photo that opens on main is refused, except one whose samples alone can't fit (and, under a ceiling below about 2.1 GB, a damaged raw that its decoder stops on a size limit).

## PR body draft (whole PR, final state)

Title: Refuse a photo too large for this computer's memory instead of crashing

Fixes #4790

A photo whose file states a size this computer can never hold used to end the app when its decode's allocation failed. Unsaved work was lost. Now the loader refuses such a photo first, with an error that says how much memory it needs. This covers opening, previews, thumbnails and export, in the app, the CLI, automation and the web.

What is refused:
- Only what certainly can't fit. The need is a floor: the buffers every decode at that size holds at once. The working memory around them is not counted.
- It is compared with what the process can ever have, not with what is free now. That is the computer's memory and swap together, at least twice its memory unless a container limits both. Where the swap size isn't known (macOS grows it as needed), memory alone refuses nothing. FreeBSD's swap is read with `sysctl`. An address-space limit (`ulimit -v`, a 32-bit build, wasm) always counts.

How each kind of photo is priced:
- Images are priced from their header, as their decoder will read them:
  - a JPEG by its samples beside the decoder's coefficients or the picture it converts to (fitted for a small preview, also with a colour profile);
  - a HEIF or AVIF at the canvas it is decoded on before its crop;
  - other formats at their full-size picture.
- A raw is decoded once, with no header read before it. Its samples are held to the ceiling by the decoder's own sample cap, which counts what the header declares before it unpacks anything. What is developed from them is then admitted from what was decoded: binned, or whole, a Bayer raw developed with AHD as the float copy of its active area beside the picture of its default crop, or the whole area's picture if that is lower.
- A damaged raw, or one of an unsupported variant, still shows its embedded preview with its notice, unless its samples alone can't fit. A raw that decodes but can't be developed is a memory error for every caller, never its preview.
- A merged DNG's reduced copy is read when it can fit at the least a copy holds, then priced as a whole raw is. A copy refused at its own price is an error, not traded for the larger picture.

Large raws, panoramas and scans that open today still open: a 200 MP raw needs under 3 GB.

Not covered:
- A photo that passes this check can still run out of memory later, while it is rendered.
- Merge frames, a watermark image, map tiles, an embedded preview read on its own, and the raw decodes of DNG export, conversion and denoise are not checked.
- Under a ceiling below about 2 GB, a damaged raw that its decoder stops on a size limit reports memory, not its preview.

Checks: fmt; clippy -D warnings with and without heif; lib tests of engine (memory, files, merge, preview, heic filters), raw, codecs (with heif, plus its integration tests), raster and sysmem; wasm check. Not run: cargo xtask ci, the full engine and ui-egui suites, the CLI and MCP end-to-end tests, and runs on macOS, Windows or FreeBSD.
