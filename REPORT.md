Reviewed: e868aef8d2c80fa263adf1fcd38a7ef36dfdae46
Verdict: NOT CLEAN

Review of pull request #6942 as a whole (claude/6942-d6, 10 commits on merge base e8d58db2d) against upstream main. Read in full: admission.rs, the loader's raw and image paths, the raw, codecs, raster and sysmem diffs, and the pinned craft-libs (ef61dfc) develop, raw (dng, pef, arw, tiffraw) and AVIF paths. The newest two commits (6384dcb, e868aef) were read line by line.

Neighbour list (mine, made before reading the author's report)
- load_bytes_now raw path: reduced copy (decode_reduced_within), admit_mosaic, decode, preview_reason fallback, admit_raw, binned / whole (AHD window, bilinear) development, the denoise twin, outlier suppression.
- load_bytes_now image path: admit_file, then the HEIF thumbnail fallback (decode_copy).
- Callers: open, loupe, thumbnails (allow_reduced), Smart Preview builds, export, CLI render, MCP, web worker (wasm 4 GB address space). Smart Preview fallback on any error.
- Header probes run before every raw decode (probe_mosaic → craft_raw::probe_info) and the formats whose header read decodes samples (ERF/MEF, PEF without crop tags, compressed NEF rows).
- Every image format priced Whole: PNG, TIFF, WebP, PSD, GIF, BMP, JXL, AVIF. Is the header size the size each decoder allocates? HEIF and AVIF crop a coded canvas.
- JPEG: reduced DCT (12-bit only), fitted conversion (8-bit), CMS conversion, CMS failure.
- merge/plan.rs PhotoSize::from_header and of_raw (merge planning, read_size for JPEG).
- bin_factor (loader, render_bench example), binned_area, RawInfo::can_bin.
- raster get_clamped and zip_map callers (size-mismatch behaviour).
- Ceiling: Linux cgroup v1/v2, /proc/meminfo, ulimit; Windows commit limit; macOS (unknown swap); FreeBSD sysctl; 32-bit and wasm.
- Nothing is persisted: catalog, sidecars, caches and undo only see a load error, as for any unreadable file.
Compared with the author's list: theirs has no line for the other image formats' decoders (AVIF), and lists the PEF re-read as cheap.

Findings

1. Medium, regression: a Pentax PEF without crop tags is now fully decoded twice on every load, and its samples are allocated before admission.
crates/engine/src/memory/admission.rs:268 (header_unpacks_samples) and :281, crates/raw/src/lib.rs:157 (probe_mosaic → craft_raw::probe_info), called from crates/engine/src/files/load.rs:124 before every whole-raw decode. In the pinned craft-raw, pef.rs:179-180 (`let read = if tagged.is_some() { mode } else { Mode::Full }`) makes the header read of a PEF whose maker note has no crop origin/size (0x0038/0x0039) decode every sample (Huffman or uncompressed) to find its dark borders.
Scenario: opening, scrolling thumbnails without a reduced copy, or exporting such PEFs. Main decodes each file once. The PR decodes it in probe_mosaic, drops the samples, then decodes it again. That roughly doubles decode time. The mosaic is also held in the probe before admit_mosaic can refuse it, so the guard does nothing for these files. This is the same problem the bot raised for ERF/MEF (its finding 5), which this PR fixed only for those two formats. The author's report (item 12, follow-up 1) says a PEF "reads its borders twice" at about 3 % cost. That is wrong for PEF: the 3 % figure is for the NEF row probe, and a PEF without crop tags re-reads its whole sensor.
Root-cause fix: never run a sample-reading header probe before the decode. Get the mosaic size from a read that touches no samples (the IFD's width × height × samples per pixel, or a craft-raw geometry probe that never reads samples). Failing that, treat every format whose header read can decode samples (PEF without crop tags included, as craft_raw::probe_info's doc lists them) like ERF/MEF: decode first, admit after. Add a test that counts decodes, or that a PEF fixture without crop tags takes the ERF/MEF path.

2. Medium, the maintainer's HEIF miss, still open for AVIF: a cropped AVIF is priced at its displayed size, not the canvas its decoder fills.
crates/codecs/src/lib.rs:282 (decode_canvas_bytes: "None for every other format (decoded at the size it tells)") and crates/engine/src/memory/admission.rs header(), with crates/codecs/src/avif_decode.rs:41 and :124. The repository's own comment there says probe_size reports the clap-cropped size while the decoder builds the stored, pre-crop canvas (a picture store of up to 4 GB).
Scenario: an AVIF whose ispe is about 30000 × 30000 with a 100 × 100 clean aperture, opened in a 2 GB container or under `ulimit -v` of a few GB. Admission prices 100 × 100 × 12 bytes and admits it. The decoder then allocates the stored canvas, and the process aborts: the exact failure thread PRRT_kwDOU1ac_M7JK9UO describes for HEIF, which 6384dcb fixed for HEIF only. The author lists it as follow-up 5. It is in the PR's scope (the admission says it decides from the header before any pixel), and the doc line above is false for AVIF.
Fix: make decode_canvas_bytes return the stored canvas for AVIF too (ispe × 3 or 4 channels × 2 bytes, or the picture-store budget the decoder is given), and add an AVIF case where only the displayed size fits.

3. Low-medium, not a floor: an 8-bit JPEG with a profile that needs the CMS is priced at its whole float picture, but when the CMS fails it is converted fitted, so a JPEG that opens on main can be refused.
crates/codecs/src/jpeg.rs:33-35 (`!cms` in the fitted filter), against crates/codecs/src/convert.rs (rgb_or_gray falls through to the fitted sRGB conversion when cms_to_linear_rec2020 returns None).
Scenario: a 600 MP 8-bit JPEG panorama with a LUT-based RGB profile the CMS can't build, previewed at 2000 px on a 4 GB computer with no swap (ceiling 8 GB). Main holds 1.8 GB of samples plus a 2000 px fitted picture and opens it. The PR prices 1.8 GB + 7.2 GB, which is over 8 GB, and refuses it. The author's follow-up 3 says this is "not a one-line fix" because it would need the CMS at pricing time. But a floor only needs the lower of the two ways, which is exactly what this PR does for the AHD window ("the lower of the two: a floor whichever way the developer takes"). Dropping `!cms` from the filter makes the price the fitted picture: a true floor, one line. So the REVIEW reply line ("No photo that opens on main is now refused, except one whose samples alone can't fit") is not true as written.
Fix: drop `!cms` from the fitted filter in jpeg::buffers (fitted_while_converted already encodes the rest). Add a test that an RGB LUT profile at 1/4 size prices the fitted picture.

Nits
- crates/engine/src/memory/admission.rs:55: COPY_SAMPLE_BYTES says a copy over the cap "can't be held whatever its samples per pixel". A one-sample-per-pixel (CFA) reduced copy binned by 4 or more holds about 2.8 B a sample, so the claim is false for that case. Such copies are rare (merged DNGs keep linear copies), and the full picture is still tried. Either word the comment as a choice, or price at 2 B + 13/16 B for CFA copies.
- crates/engine/src/merge/plan.rs:104: of_raw, which this PR moved and now shares with admission, still says there is "no Bayer AHD window of the default crop alone since it moved to craft-develop". Admission now relies on that window (e868aef), so the comment contradicts code in the same PR.
- The finding 2 reply ("A damaged or unsupported raw gets its embedded preview with its notice, as on main") should add "unless its samples alone can't fit", as the report's root cause 2 says. The What's New line "a raw that can't be decoded still shows its embedded preview" has the same gap.

Regression pass (inputs whose result differs from main, whole diff)
- Any photo whose floor is over the ceiling: refused with a memory error. A raw is checked on its samples before the decode and on its development after (from the decoded header). Intended, where the price is a true floor. It is not a floor for finding 3.
- A damaged or unsupported raw: main's embedded preview, except when its samples alone are over the ceiling (memory error). Intended, stated.
- An untagged PEF: decoded twice (finding 1). Not intended.
- A merged DNG thumbnail: its reduced copy is read only under ceiling / 5 B a sample, then priced by its own header. A copy refused at its price is an error. A copy over the cap falls back to the full picture's own admission. With memory unknown, identical to main (max_samples usize::MAX). Intended (nit on CFA copies).
- A full-size Bayer AHD raw with no list 3: priced at min(active × 12, active × 4 + crop × 12) plus the mosaic. Checked against craft-develop develop_full and ahd_window (it always holds the normalized active area and the window or whole picture beside the mosaic): a floor. Bilinear (≤ 600 px), X-Trans, cpp 3 and list 3 keep the whole price: a floor.
- A binned raw: mosaic + normalized area (lists 1/2) + binned × 13; list 1 adds sensor + area while normalizing, taken as max, not sum. Checked against RawImage::normalized and bin: a floor.
- HEIF: max(display × 12, coded canvas) and the thumbnail fallback when refused. Floor; same as main below the ceiling.
- AVIF: priced at its cropped size (finding 2). Other images (PNG, TIFF, WebP, PSD, GIF, BMP, JXL): display size × 12. Each decoder goes through convert::finish and holds a full-size float picture first (GIF at its logical screen): a floor.
- JPEG: samples + max(decoding, picture × 12). 12-bit reduced DCT, 8-bit fitted conversion, CMYK and CMS whole: a floor except on a CMS failure (finding 3).
- bin_factor: skips a factor whose area gives no block (raws under 8 px a side). On main the factor was chosen and the binning returned None, so the raw developed whole. Now it bins by a smaller factor. Intended (keeps admission's price valid). The render_bench example sees the same choice.
- merge plan: raws read through probe_geometry (no ERF/MEF white balance estimate, same geometry, tested). JPEG read_size now through markers, so arithmetic-coded and odd JPEGs get a size. Intended.
- convert.rs refactor (fit_target, fitted_while_converted, converted_by_cms): same choices as main, line by line, including a model mismatch and a CMS failure falling through.
- HEIF decode: decode() passes opts.max_pixels as the thumbnail cap, same as main.
- raster get_clamped on an empty image: the default value, not a panic. zip_map of mismatched sizes: their overlap, not a panic. Main panicked. Intended.
- Ceiling: Linux (cgroup v1 memsw, v2 memory.max + swap.max, meminfo), Windows (commit limit), FreeBSD (sysctl, new), macOS (unknown swap, so only address-space limits refuse), 32-bit and wasm (4 GB). With unknown memory, nothing is refused. On every platform, main refused nothing.

Tests
- The new window test fails with the window reverted (I set the window to never apply; it fails at admission.rs:528). The relations it checks are exact on both sides of the price, which is enough to catch a half-right price (area copy left out, no min).
- No test covers finding 1 (formats whose header read decodes samples), finding 2 (AVIF crop) or finding 3 (a JPEG whose CMS fails).
- The tests prove what admission admits, not that the price is at or below what the decoders really hold. That was settled here by reading craft-develop and craft-raw, not by measuring.

Checks run
- cargo fmt --all --check: ok.
- cargo test --lib, RUST_TEST_THREADS=2: lightcraft-engine filters memory:: and files::tests:: (150 passed, 1 ignored), merge:: and preview (460 passed, 1 ignored); lightcraft-raw (132), lightcraft-raster (69), lightcraft-codecs (132), lightcraft-sysmem (33, 1 ignored). All passed. Default features, so the HEIF-only tests were not built.
- Revert run of a_full_size_bayer_raw_is_priced_by_the_window_it_demosaics: fails without the window, as stated above.
- cargo clippy -p lightcraft-engine -p lightcraft-codecs -p lightcraft-raw -p lightcraft-raster -p lightcraft-sysmem --lib --tests -- -D warnings: ok (default features).
- Diff hygiene: no CRLF, no scratch or non-source files, no other vendors' product names in added prose or commit messages.
Not run: the heif feature tests, wasm check, the CLI ulimit e2e tests, the full engine and ui-egui suites, cargo xtask ci, and anything on macOS, Windows or FreeBSD. No timing of the PEF double decode (no PEF in this environment); finding 1 is from reading pef.rs.

Out-of-scope follow-ups
- Windows reads the current commit limit (GlobalMemoryStatusEx), not what a system-managed page file can grow to. Floor-safe only because twice the memory is the minimum (crates/sysmem/src/lib.rs installed_memory).
