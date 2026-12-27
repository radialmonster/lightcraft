Reviewed: 1d8d473e7f8f2c65795c1e30dd8b7cd893d0d640
Verdict: CLEAN

review-6942-d10: PR #6942 (issue #4790) as a whole at claude/6942-d10, merge base e8d58db2d with upstream main. The newest commits, 65f9ddb78 and 1d8d473e7, are read closely.

Neighbour list (mine, made before reading the author's)
- HEIF small request: the thumbnail the codec picks, with the primary admitted, and with it refused (loader load.rs:351-360, codecs heif.rs decode_from, craft-heif decode_thumbnail/decode_item).
- HEIF full read (export, max_edge = MAX): no thumbnail is picked, so the result is the primary or the memory error.
- Other callers of lightcraft_codecs::decode on HEIF outside the loader (quick previews, CLI): no ceiling, same as main.
- TIFF: the page the decoder opens (default_page) against the size used for pricing and for merge planning (merge.rs:246, :311 via PhotoSize::from_header).
- Raw that can't be decoded (unsupported variant, damaged): its embedded JPEG, JXL or TIFF stand-in (load.rs:133-141, preview.rs:82-97).
- The camera look's preview decode during a load (camera_preview/proxy.rs:123), and the public load_embedded_preview (tests and render_bench only).
- Memory unknown (Ceiling::default): every path must give main's result.
- Wasm: the same code; tiff_info is not feature-gated.
- Caches, catalog, undo, sync, MCP, web worker: nothing stored changes. The loader is read-only, so no file, edit or setting can be lost or mixed up.
The author's list covers all of these. The camera look's read (proxy.rs:123, unchanged main code) is declared as a follow-up and in the PR body.

Root cause
- Thread PRRT_kwDOU1ac_M7JQZBS. The cause I found before reading the author's: the picture is picked in the codec (heif.rs decode_from, the `thumb` match) and priced in the engine. In d9 the price reached the picker only on the refused branch (decode_copy). On the admitted branch, codecs::decode passed opts.max_pixels as the thumbnail limit.
  The fix passes the price into the picker on both branches, through one entry point (decode_within, lib.rs:188). decode_copy is gone. That removes the cause rather than adding a check at one caller.
  Other routes I tried to the same fault:
  - craft-heif picks the smallest thumbnail at or above min_edge before checking its limit. decode_item then checks coded size, transformed size and grid canvas against max_pixels = min(opts.max_pixels, copy_pixels) before allocating (craft-heif lib.rs:413-428). An over-limit thumbnail is an Err, which `.ok().flatten()` turns into the primary when admitted, or None.
  - A grid thumbnail with a small ispe: the canvas is checked by its real size (lib.rs:422-427).
  No route decodes a thumbnail past the ceiling.
- TIFF: default_page in size() (tiff_codec.rs:72) is the same function open_page uses in the pinned decoder (craft image-codecs tiff/decode.rs:61-75). The price and the pick are one computation, at the root.
- Raw fallback: stand_in_image is called once, and the same bytes are admitted (admit_image) and decoded (decode_stand_in). JPEG stand-ins are priced by jpeg_decode_buffers over the same decode_for_fit path that decode_jpeg_with_fallback takes; the fallback colour hint does not change the buffers. Root, not symptom.
- The maintainer's note has its reply line in the author's report, starting with its id. It is true: the thumbnail is held to image_copy_pixels whether or not the primary is admitted, and the admitted primary is shown otherwise.

Regression pass (inputs whose result differs from main, whole diff)
- With memory unknown, I checked these paths against main:
  - raw: cap = usize::MAX, so the Limit arm is not taken and admit_raw returns Ok;
  - HEIF: the thumbnail limit is min(opts.max_pixels, MAX), as on main;
  - TIFF: the size feeds only pricing and merge planning.
  All match main.
- Differences under a known ceiling, all intended by #4790:
  - a photo whose floor exceeds the ceiling gets a memory error (was: a crash or a decode);
  - an admitted HEIF whose thumbnail is past the ceiling shows the primary;
  - a TIFF with a reduced copy first is priced and merge-planned at its full page;
  - a TIFF that header() refused (unsupported layout) is now priced, so its error can become the memory one (same outcome: an error);
  - an unsupported raw whose preview can't be held gets a memory error, not the unpriced preview;
  - a raw whose development can't be held gets an error, never its preview.
- Earlier rounds' rules: the copy-pixel price and the decode_within/whole cases are tested just inside and just outside the limit (thumb, thumb-1, and 2 bytes below the price in the engine). The ordinary case, a fitting thumbnail, still reads only the thumbnail.

Findings
None.

Nits
1. preview.rs:76-78: load_embedded_preview with Ceiling::default still reads the stand-in's headers for admit_image, which can't refuse. This costs only a header parse, and only tests and render_bench call it.
2. The TIFF stand-in of an unsupported raw has no test of its own; the author says so.

Out-of-scope follow-ups (main's code, untouched)
1. Import records the first IFD's size of a TIFF with a reduced copy first (codecs tiff_codec.rs header via read_header). Scenario: a TIFF saved with a thumbnail IFD first shows 4×3 in the catalogue while the decode is 32×24. read_size now disagrees with read_header for such files.
2. camera_preview/proxy.rs:123 and tiff_codec.rs decode's first-IFD TooLarge figure, both as the author lists them.

Checks
Run at 1d8d473e7 with RUST_TEST_THREADS=2, all passing:
- cargo fmt --all --check;
- cargo clippy -p lightcraft-codecs -p lightcraft-engine --all-targets --features lightcraft-codecs/heif -D warnings;
- lightcraft-codecs (heif): lib, 139 tests, and integration tests, 81 passed with 1 ignored;
- lightcraft-engine (heif) lib with the filters memory:: files:: merge:: heif heic: 329 passed, 1 ignored.
Revert probe: with the loader passing u64::MAX as the thumbnail price when admitted (d9's behaviour), a_heic_thumbnail_is_held_to_the_ceiling_when_its_primary_is_admitted fails at admission.rs:805. I restored the file afterwards.
Not run:
- the wasm check (no wasm32 target installed);
- codecs without heif;
- the full engine and ui-egui suites, and cargo xtask ci;
- the raw, raster and sysmem tests;
- the CLI and MCP e2e tests;
- macOS, Windows and FreeBSD.
