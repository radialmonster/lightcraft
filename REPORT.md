# 6942-d10

Branch claude/6942-d10. Head 1d8d473e7f8f2c65795c1e30dd8b7cd893d0d640, base b0c5b14440f86e774c45835d22d27d0313b6ea32 (claude/6942-d9). No merge of main.
Deviation from the brief: two commits, not one. 65f9ddb78 is the change. 1d8d473e7 adds a TIFF test case and an existing test's update. I had already pushed the first, and the rules forbid a force-push. Squash on merge if one commit is wanted.

PRRT_kwDOU1ac_M7JQZBS: Fixed. The thumbnail is now held to the process's limit whether or not the primary is admitted. A thumbnail past that limit is not decoded, and the admitted primary is shown instead. One codec call (decode_within) now takes the caller's price for each picture it may pick. It replaces the old decode/decode_copy split. Test: a_heic_thumbnail_is_held_to_the_ceiling_when_its_primary_is_admitted.

REVIEW: Since 6384dcbb0:
- A raw is decoded once under its decoder's sample cap, and every raw read is counted, also on other threads (enforced by clippy.toml).
- AVIF is priced at the item the decoder takes.
- Every picture a decode may pick is now priced before it is decoded: a HEIF's thumbnail beside its admitted primary, a TIFF's first full-resolution page (not a reduced copy stored before it), and the embedded preview of a raw that can't be decoded.

## Root cause

Symptom (thread): a small request for an admitted HEIF can decode its thumbnail with no check against the process's limit.
1. d9 load.rs:350-352: when admission passed, the loader called lightcraft_codecs::decode. Only the refused branch called decode_copy with ceiling.image_copy_pixels().
2. lightcraft_codecs::decode, for HEIF, is heif::decode, which calls decode_from(bytes, opts, opts.max_pixels, true) (codecs heif.rs). decode_from chooses the thumbnail itself for a small request (heif.rs, the `thumb` match). So the codec picked a picture that the caller had priced only on the other branch.
3. Why that was possible: the pick lives in the codec and the price in the engine. The codec had two entry points, one with its own budget for the copy and one with the caller's, and the loader chose between them by how admission went. The caller's price for the alternate picture reached the codec on one branch only.
4. Deeper, the same decision elsewhere: admission priced the file from a description other than the one the decoder picks from.
   - TIFF: PhotoSize::from_header -> read_size -> tiff_codec::header -> tiff_probe::header reads the FIRST directory. The decoder opens TiffInfo::default_page, the first full-resolution page of the main chain (pinned image-codecs tiff/decode.rs:61-82, tiff_ifd.rs:421). A reduced copy stored first priced the file at the copy's size. Test before the fix: read_size gave (4, 3); the decode gave (32, 24).
   - Raw fallback: when a raw can't be decoded, load.rs called load_embedded_preview. That picks a stand-in (stand_in_image) and decodes it with no price at all.
   What these rounds had in common: each priced "the file", and the decoder then chose "a picture". The fix ties each price to the code that makes the pick.

The fix makes the pick and the price one step each time:
- HEIF: decode_within(bytes, opts, copy_pixels, whole) is one call. Each picture the decoder may take gets the caller's price: the thumbnail up to copy_pixels, the primary only if whole. decode_copy is removed. The loader calls it once, with ceiling.image_copy_pixels() on both branches.
  - The pinned craft-heif can't be told which thumbnail to take: decode_thumbnail picks the smallest whose edge is at least min_edge. Its max_pixels check runs on the item it picked, before decoding (craft-heif lib.rs:413-416, decode_item). Passing the price as max_pixels therefore prices exactly the picked item, with no change to the pin.
  - Over its price, it does not try a larger thumbnail. We fall back to the primary, as main did.
- TIFF: read_size now reads the page the decoder opens: tiff_info(bytes).default_page(), the decoder's own choice in the pinned library.
- Raw fallback: load_embedded_preview_within picks the stand-in once, admits those bytes as an image (admission::admit_image), then decodes the same bytes. load_embedded_preview (public, no ceiling) is now that function with Ceiling::default, which refuses nothing.
Other symptoms of the same cause, now fixed: the merge planner (PhotoSize::from_header) also priced such a TIFF from the reduced copy.
Simpler design considered: always price a HEIF at max(primary, thumbnail) and pass one budget. It would refuse a HEIF whose primary fits but whose hostile thumbnail doesn't. Passing the price to the picker avoids that, and it removes a function (decode_copy) instead of adding a mode.

## Neighbour list (every loader that picks among pictures)
- HEIF thumbnail or primary: changed (above).
- HEIF other callers of lightcraft_codecs::decode (export of a HEIF source through the loader is covered; quick previews and the CLI decode with no ceiling, as main). Not affected: they hold thumbnail and primary to the same codec limit.
- JPEG: one frame. jpeg_decode_buffers and the decoder share fit_target with the same fit_box (d8), so the price and the reduced decode are one computation. Covered.
- AVIF: one item, the last pitm, as the decoder (d9). No thumbnail pick. Covered.
- TIFF pages: changed. A TIFF with several full pages is priced at the first, which the decoder opens (new test case).
- PSD: header and decode both go through open_merged (psd.rs:46, :242), the same composite. Covered.
- PNG, WebP, GIF, BMP, JXL: one picture, priced at the full-size picture. GIF and WebP animations are priced at the canvas (other.rs keeps its own canvas limit). Not re-examined this round.
- Raw, whole: the decoder caps samples at raw_samples itself, then admit_raw prices what was decoded. Covered.
- DNG reduced copies (merges): decode_reduced_within picks the copy and refuses one past raw_copy_samples before it reads it, then admit_raw. Covered.
- Raw embedded-preview fallback (damaged or unsupported raw): changed. This includes a TIFF-based raw read as the TIFF it is: priced by read_size at the decoder's default page.
- The camera look's preview read (camera_preview/proxy.rs:123): a second picture held beside the admitted raw, under a fixed FIT_PREVIEW_MAX_PIXELS. Follow-up.
- Video posters: none. codecs video.rs only encodes.
- Caches, catalog, undo, sync, CLI, MCP, web: nothing stored changes. Every caller of the loader gets the same behaviour. Wasm compiles the same code (tiff_info is not feature-gated). Wasm check not run, see below.
- Failure part way: a refused picture is refused before any of it is decoded, and nothing is saved.

## Tests (RUST_TEST_THREADS=2)
New:
- engine memory::admission::tests::a_heic_thumbnail_is_held_to_the_ceiling_when_its_primary_is_admitted. The primary is admitted while its thumbnail (a 4×4 grid of tiles, 4× the primary's pixels) is past the ceiling: the primary is shown. At the thumbnail's exact price, and with memory unknown, the thumbnail is read as before. Under a ceiling holding neither, a memory error.
- The existing a_heic_thumbnail_is_admitted_on_its_own_size covers "primary refused, thumbnail admitted" and "both refused".
- codecs heif::tests::decode_within_holds_each_picture_it_may_pick_to_its_price: thumbnail at its price, alone, one pixel past it (primary), neither, an ordinary decode equal to decode_within(u64::MAX, true), and a PNG.
- codecs tiff_codec::size_tests::the_size_is_that_of_the_page_a_decode_opens: a reduced copy first, an ordinary file, two full pages, reduced copies only. read_size is checked against the decode.
- engine files::tests::the_preview_a_raw_falls_back_to_is_admitted_before_it_is_decoded: a display read and a full read, each refused two bytes below the preview's price, shown at its price, shown with memory unknown.
Changed: files::tests::a_raw_that_cant_be_decoded_keeps_its_preview_where_it_couldnt_be_developed.
- It asserted the old unpriced behaviour: the preview shown under a ceiling of the raw's samples, which can't hold that preview (its price is 368,640 B at 96 px against 98,304 B).
- It now asserts: its preview exactly where admit_image admits it, otherwise a memory error, never the raw, and the preview with memory unknown. The "raw that decodes is refused" assertions are unchanged.
- With this fixture, no ceiling refuses the samples and still holds the preview, so that case isn't shown here.
"Same number of decodes as main" for an ordinary file: not counted by a test. The codecs have no decode counter, and a global one would race. Instead, the engine and codecs tests show an ordinary HEIF still reads only its thumbnail (the picture is the thumbnail's), with memory unknown and with room. The loader makes one decode_within call where main made one decode call.

With each part reverted (run, then restored):
- Loader passing u64::MAX for the copy when admitted (d9's behaviour): the new HEIC test fails at admission.rs:805 ("the primary, not the thumbnail past the ceiling").
- The TIFF arm of read_size removed: the TIFF test fails at tiff_codec.rs:135 (left (4, 3), right (32, 24)).
- admit_image's result ignored in the preview: the preview test fails at tests.rs:1454 (the preview was shown instead of refused).
Half-right versions:
- Slack in the copy price (COPY_PIXEL_BYTES / 2): both HEIC tests fail (admission.rs:805, :777).
- TIFF priced by its largest page rather than the decoder's: it passed the first TIFF cases, so I added the two-full-pages case. It now fails at tiff_codec.rs:140 ("the first page, not the largest").
- Preview priced only for display reads: covered by the full-read half of the preview test (not run separately).
- A JPEG stand-in only: the TIFF stand-in has no test of its own.

## Checks (at 1d8d473e7 unless noted)
Run, passing:
- cargo fmt --all --check.
- cargo clippy -p lightcraft-engine -p lightcraft-codecs --lib --tests -D warnings, with and without lightcraft-codecs/heif.
- Lib tests:
  - lightcraft-codecs (heif), all 139, at 65f9ddb78 plus the TIFF case;
  - lightcraft-engine (heif), filters memory:: files:: merge:: heif heic: 329 passed, 1 ignored (pre-existing).
Not run:
- the wasm check (the wasm32 target isn't installed here);
- codecs without heif (lib tests), and codecs integration tests (tests/it, including header.rs's read_size checks);
- the full engine and ui-egui suites, and cargo xtask ci;
- the CLI and MCP e2e tests;
- raw and raster tests;
- macOS, Windows and FreeBSD.

## Reading my diff as a new change
Rules added:
- the copy is held to image_copy_pixels on both branches;
- a TIFF's size is that of its default page;
- a raw's fallback preview is admitted.
Inputs whose result differs from d9:
- A HEIF under a known ceiling whose primary is admitted and whose thumbnail costs more than the ceiling holds: the primary is shown (was: the thumbnail). Intended.
- A TIFF whose first directory is a reduced copy or mask: priced at the page decoded, so a ceiling can now refuse one that was under-priced. Intended. Merge planning sizes it the same way.
- A TIFF that tiff_probe::header refused (an unsupported layout or compression, or over the default pixel limit): read_size now gives a size from the directories, where before it gave none. So it is priced, and refused if over the ceiling, where before it was admitted and refused by the decoder. Same outcome (an error), but the message can now be the memory one.
- A raw that can't be decoded, under a known ceiling smaller than its preview's floor: a memory error (was: the preview, unpriced). Intended.
With memory unknown (Ceiling::default, usize::MAX holds), every path gives main's result.

## PR body draft (whole PR, final state)

Title: Refuse a photo too large for this computer's memory instead of crashing

Fixes #4790

A photo whose file states a size this computer can never hold used to end the app when its decode's allocation failed. Unsaved work was lost. Now the loader refuses such a photo first, with an error that says how much memory it needs. This covers opening, previews, thumbnails and export, in the app, the CLI, automation and the web.

What is refused:
- Only what certainly can't fit. The need is a floor: the buffers every decode at that size holds at once. The working memory around them is not counted.
- It is compared with what the process can ever have, not with what is free now. That is the computer's memory and swap together, at least twice its memory unless a container limits both. Where the swap size isn't known (macOS grows it as needed), memory alone refuses nothing. FreeBSD's swap is read with `sysctl`. An address-space limit (`ulimit -v`, a 32-bit build, wasm) always counts.

How each kind of photo is priced:
- Every picture a decode may pick is priced before it is decoded, from the same choice the decoder makes:
  - a HEIF's thumbnail, which a small request reads first, is held to the ceiling whether or not its primary image fits; a thumbnail past it falls back to the primary, if that was admitted;
  - a TIFF at the page its decoder opens (its first full-resolution page, not a reduced copy stored before it).
- Images are priced from their header, as their decoder will read them:
  - a JPEG by its samples beside the decoder's coefficients, or by the picture it converts to (fitted for a small preview, also with a colour profile);
  - a HEIF or AVIF at the canvas its primary image is decoded on before its crop;
  - other formats at their full-size picture.
- A raw's samples are unpacked once, with no header read before its decode. The decoder's own sample cap holds them to the ceiling; it counts what the header declares before it unpacks anything. What is developed from them is then admitted from what was decoded:
  - binned;
  - or whole: a Bayer raw developed with AHD as the float copy of its active area beside the picture of its default crop, or the whole area's picture if that is lower.
  Every raw read goes through one counted place (enforced by clippy.toml), and a test checks that a load reads once.
- A damaged raw, or one of an unsupported variant, still shows its embedded preview with its notice. That preview is priced as an image of its own before it is decoded. A raw that decodes but can't be developed is a memory error for every caller, never its preview.
- A merged DNG's reduced copy is read when it can fit at the least a copy holds, then priced as a whole raw is. A copy refused at its own price is an error, not traded for the larger picture.

Large raws, panoramas and scans that open today still open: a 200 MP raw needs under 3 GB.

Not covered:
- A photo that passes this check can still run out of memory later, while it is rendered.
- These are not checked:
  - merge frames;
  - a watermark image;
  - map tiles;
  - an embedded preview read on its own (quick previews, and the camera look's fit);
  - the raw decodes of DNG export, conversion and denoise.
- Under a ceiling below about 2 GB, a damaged raw that its decoder stops on a size limit reports memory, not its preview.

Checks: fmt; clippy -D warnings with and without heif; lib tests of engine (memory, files, merge and HEIF filters) and codecs (with heif). Earlier rounds also ran the wasm check, the codecs integration tests, and the raw, raster and sysmem lib tests. Not run: cargo xtask ci, the full engine and ui-egui suites, the CLI and MCP end-to-end tests, and runs on macOS, Windows or FreeBSD.

## Follow-ups (outside this PR)
1. camera_preview/proxy.rs:123: the camera look decodes the raw's embedded JPEG during a load, under the fixed FIT_PREVIEW_MAX_PIXELS, not the ceiling. Scenario: a raw with a hostile oversized preview, on a small container.
2. codecs tiff_codec.rs decode: its decode_info pre-check reads the first directory. A refusal of the real page reports TooLarge with the first directory's size, so the message is wrong (the refusal is right).
3. craft-heif decode_thumbnail: a picked thumbnail past max_pixels is not replaced by the next larger one (library pin; the fallback is the primary).
4. From earlier rounds:
   - craft-raw cr2.rs:256 returns Corrupt over the cap;
   - craft-raw has no distinct "over max_samples" error;
   - craft-raw arw.rs/arw6.rs/coolpix.rs don't check the cap;
   - merge/plan.rs probe_geometry unpacks some formats;
   - the ORF header read;
   - Windows reads the current commit limit.
