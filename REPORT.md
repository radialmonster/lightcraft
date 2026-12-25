# Report: storytold/lightcraft#4790 (raster allocation and panics)

Branch: claude/4790-raster-alloc
Head: 29478fba5071f135d592338e5dedd44f94a4e012
Base: upstream/main 22af65b40919594b5457d091c9af0106b4126b24

## Recheck
All three parts were still present on main in crates/raster/src/lib.rs:
- Image::new and filled use vec!, which aborts when the allocation fails.
- get_clamped called clamp(0, width - 1), which panics on an image with no pixels.
- zip_map used assert_eq! on the two sizes.

I could not read GitHub issues or PRs from this session (403), so I did not search for duplicate open PRs. I read closed PR #3008 from git (fetched as pull/3008/head).

## Root cause
The sizes that come from files already have limits before the decoder allocates anything:
- Codecs refuse more than 1 Gpx (DecodeOptions::max_pixels), and the craft decoders cap max_alloc.
- Raw refuses more than MAX_SAMPLES = 2^30 (checked_pixel_count).
- Render and export sizes are capped by pipeline::check_output_size (65535 px a side, 1 Gpx) and by export's MAX_ENLARGED_PIXELS and too_big_for_memory.
- The panorama canvas is capped by MAX_MEGAPIXELS, MAX_EDGE and the caller's check. An HDR merge has the size of its inputs.
- Masks and mattes follow the image size, or semantic.rs's MAX_MASK_SAMPLES.

The gap comes after decoding. The decoded samples go into a float picture of 12 bytes a pixel (16 with alpha), and that allocation cannot fail gracefully. This happens in codecs convert::finish, and in raw normalized, demosaic and the develop_balanced* paths. A header within the limits (up to about 1 Gpx) can need 12 GiB. Two things can then go wrong:
- An allocator that refuses this (the Windows commit limit, a small machine) aborts the process, and unsaved work is lost.
- On wasm32 the byte count is past isize::MAX, so vec! panics with "capacity overflow".

The file itself can be small, because a well-compressed raw or PNG decodes to a large buffer.

## What changed
- raster: a new AllocError and Image::<T>::check_alloc(w, h). It does a checked w*h, then try_reserve_exact, then releases the buffer. Nothing is written, so there is no pass over the pixels. An overflow on a 32-bit target is an error.
- raster: get_clamped no longer panics. Coordinates clamp with saturating_sub, and the read uses data.get(..).unwrap_or_default(). That is the same single bounds check per pixel as before. An empty image or a short buffer reads T::default().
- raster: zip_map no longer asserts. The output keeps self's size, and the default value stands in wherever other (or a short buffer) has no pixel. Equal sizes keep the zipped fast path, and the size test runs once per row, not per pixel.
- codecs, convert::finish: before building the float picture, it checks Rgb32f and the alpha Plane for the decoded size. A failure returns Error::TooLarge(w, h), which the user sees as "image too large: W×H". The full-size check is skipped only for an 8-bit JPEG preview that is reduced while its rows are read and is not CMYK, CMS-converted or already linear. That path never holds the full-size picture.
- raw: check_develop_memory checks an Rgb32f of the raw's size. It runs in normalized() (so also in develop() and denoise), develop_balanced, develop_balanced_masked and take_develop_balanced_masked (the app's load path). A failure returns RawError::Limit("not enough memory to develop this raw").
- CLI hostile-input sweep (apps/lightcraft-cli/tests/it/cli.rs): a new test, render_refuses_files_whose_header_claims_a_huge_picture.
  - Inputs: PNG, TIFF and DNG headers that claim 65535×16385 (just over 1 Gpx), and 2^31-1 or 2^32-1 square, each with almost no data behind them.
  - It checks for a nonzero exit code (not a signal), no "panicked", a non-empty error and no output file.
  - It allocates nothing large and does not depend on the machine's memory.
- docs/whats-new.md: one Unreleased entry.
- Credit: PR #3008 by FredApps, credited with a Co-authored-by line in the commit. Reused ideas: AllocError, reading defaults in get_clamped and zip_map, and some test cases. I did not take its 64 GiB cap or its try_new that fills the buffer. Filling would add a write over the whole picture on the hot decode path.

## Tests, and which fail without the change
- lightcraft-raster tests::get_clamped_reads_a_default_from_an_image_with_no_pixels and tests::zip_map_of_images_of_different_sizes_keeps_its_own_size: I ran both against the old get_clamped and zip_map bodies. Both panicked (2 failed, 68 passed). With the fix, all 70 tests pass.
- tests::check_alloc_refuses_a_size_that_overflows tests the new API, so it cannot fail on the old code.
- The codecs and raw checks have no test that fails without them. On 64-bit, reaching them needs either a real multi-GiB buffer (the task rules that out) or a wasm32 test run. They are a few lines each and can be checked by reading.
- The CLI sweep test passes with and without the change. All six inputs are refused at the existing decoder limits ("image too large", "limit exceeded: image too large"). I added them because the task asked for these inputs in the sweep, and they guard against those limits regressing into a crash.

## Checks run
- cargo fmt --check for raster, codecs, raw and lightcraft-cli: clean.
- cargo clippy --all-targets -- -D warnings for raster, codecs and raw: clean. The same for lightcraft-cli: clean.
- cargo test for raster, codecs and raw, lib and integration tests: all pass. One test is ignored, as it already is on main.
- cargo test -p lightcraft-merge --lib: 29 pass.
- cargo test -p lightcraft-pipeline --lib with the filters guided and mask: 88 pass.
- cargo test -p lightcraft-cli --test it render_refuses_files_whose_header: passes.
- cargo check --target wasm32-unknown-unknown for raster, codecs and raw: clean.

## Checks not run
- cargo xtask ci --quick and the full cargo xtask ci (time and memory here).
- The full pipeline, engine, mcp and ui-egui test suites.
- xtask layers, assets and parity. No manifests or assets changed.
- The Windows CI leg.

## Follow-ups (not fixed here)
- crates/raster/src/lib.rs, Image::map, row and row_mut slice data[y*w..(y+1)*w]. They panic when an Image's pub fields disagree with its buffer, for example map on Plane { width: 4, height: 4, data: vec![0.0; 3] }. No file-driven path builds such an image today.
- crates/raster/src/lib.rs, Image::new, filled and from_fn: on a wasm32 release build, width * height wraps (70000 × 70000, for example). The result is a short buffer with a large size, and later indexing panics. The decoder limits and the new checks make this unreachable, but a checked constructor would close it for every caller.
- On systems that overcommit memory (the Linux default), check_alloc passes, and the out-of-memory killer can still end the process once the pages are touched. Only a memory-budget check like export's too_big_for_memory would cover decode and develop as well.
- crates/raw/src/binned.rs (the half-size preview develop) is not checked. Its buffers are a quarter of the full size.

## Draft PR
Title: Refuse pictures too large to allocate, and stop raster panics on empty or mismatched images

Body:
A raw or image file can claim a picture size that is within the decoders' pixel limits and still need more memory than the computer can give its 12-byte-a-pixel float copy. A 32-bit or web build has even less room. That allocation could not fail gracefully: it ended the app with an abort, losing unsaved work, and panicked on wasm. Decoding and raw development now check that allocation first and return an error ("image too large: W×H", or "not enough memory to develop this raw").

- raster: Image::check_alloc reserves and releases a buffer of the given size, without writing it or making a pass over it. An overflowing or refused size returns AllocError.
- codecs: the decode's last step checks the full-size float picture and the alpha plane before building them. An 8-bit JPEG preview reduced while it is read is not held to the full size.
- raster: get_clamped on an image with no pixels reads the default value instead of panicking. zip_map of two different sizes keeps the first image's size and reads defaults where the second has no pixel, instead of asserting. The per-pixel paths are unchanged.
- raw: normalized and the balanced develop paths check the demosaiced picture first.
- CLI hostile-input sweep: PNG, TIFF and DNG headers that claim pictures just past and far past the pixel limits are refused without a crash.

This builds on the ideas in #3008 by FredApps, who is credited in the commit.

Tests: two raster tests fail without the fix (get_clamped on empty images, and zip_map with mismatched sizes). The codec and raw checks are a few lines each and have no failing-without test, because reaching them on 64-bit would mean a multi-GiB allocation. The CLI sweep inputs pass before and after the change, since the decoders' own limits refuse them. They are there to keep those limits from regressing into a crash.

Checks run: fmt; clippy --all-targets -D warnings for raster, codecs, raw and lightcraft-cli; tests for raster, codecs and raw; merge lib tests; pipeline lib tests filtered to guided and mask; the new CLI test; the wasm32 check for raster, codecs and raw. Not run: cargo xtask ci, the full engine, pipeline and ui-egui suites, and the Windows leg.

Fixes #4790
