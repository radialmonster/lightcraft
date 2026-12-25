# Report: storytold/lightcraft#4790, round 2 (admission before decode)

Branch: claude/4790-r2 (pushed to origin)
Head: 97d8ccbed8db21cde5710971e6b3c833734404dd
Base: upstream/main cc97511474b2742570d03a103ac6f4d0ab9737e9

## What was kept from claude/4790-raster-alloc, and what was not
Kept: the get_clamped fix and its test, and the CLI header-claim sweep inputs (PNG, TIFF, DNG, just past and far past the pixel limit).
Dropped: the reserve-and-release probe (Image::check_alloc) and its calls in codecs convert::finish and raw (normalized, develop_balanced*). The review was right: it only protected the first float copy, and the same photo aborted later. Also dropped: zip_map inventing default pixels on a size mismatch.

## Root cause
A header can claim a picture within the decoders' pixel limits (up to about 1 Gpx) whose decode needs more memory than the process can ever get. The allocation that fails aborts the process (lost work). There was no check against the photo's memory need before decoding.

## What changed
- engine, new crates/engine/src/memory/admission.rs. One check before any decode, in files::load::load_bytes_now (crates/engine/src/files/load.rs:87). Every loader goes through it: the fs loader, the reduced loader, the denoise pair loader and the web store. So the GUI, CLI, MCP and web all get the same error.
  - The size comes from the header, using the merge planner's PhotoSize::from_header (raw probe_info or codecs read_size).
  - The need is a floor, not an estimate. It counts only the buffers that every decode at that size holds at once:
    - a raw: its mosaic at 2 bytes a sample, plus the demosaiced active area at 12 bytes a pixel at full size, or the fitted picture when it is binned;
    - a JPEG asked for at a smaller size: the fitted picture (it is reduced while it is read);
    - any other format: the full-size float picture at 12 bytes a pixel.
  - The ceiling is what the process can ever have, not what is free now:
    - twice total_ram (RAM or the cgroup limit), which leaves room for swap and memory compression;
    - a hard address-space limit: ulimit -v or -d on Linux, and 4 GiB on 32-bit or wasm.
    - Unknown memory (Windows today) refuses nothing except past the 32-bit limit.
  - How the line was chosen: refuse only when buffers that must exist together are larger than any memory the process can reach. A 200 MP raw needs about 2.8 GB, a 400 MP panorama 4.8 GB and a 300 MP scan 3.6 GB, so all of them pass on an 8 GB computer (unit-tested). A preview of a JPEG or binned raw is judged at the preview's size.
  - The error names memory and says the need, for example: "not enough memory to open this 20000 × 20000 photo: it needs at least 4.8 GB, and LightCraft can use at most 4.1 GB here", or "... more than twice this computer's memory (N GB)".
- sysmem: address_space_limit() and parse_address_space_limit() read the soft RLIMIT_AS and RLIMIT_DATA from /proc/self/limits. Std only, no unsafe.
- raster: Image::try_new(w, h) reserves with try_reserve_exact and keeps the buffer, as denoise-core and print/compose do. It fills in parallel with the parallel feature. Error type: AllocError.
- codecs: convert::finish builds the alpha plane, the passthrough picture and linearize's full-size pictures with try_new. They are the largest header-sized buffers. A failure is the new Error::OutOfMemory ("not enough memory for a W × H picture").
  - Cost, measured: about 13 to 18 ms extra per 24 MP buffer on 4 cores (37 to 43 ms against 24 to 25 ms for allocating and filling). The cause is one extra write pass, because safe Rust has no fallible zeroed allocation.
- raster: get_clamped on an empty image (or a short buffer) reads T::default(). zip_map now returns Result<Image, SizeMismatch> when the sizes differ or a buffer does not hold its size. It never invents pixels. Callers:
  - pipeline guided_coeffs, guided_cross and guided_cross_coeffs return the error.
  - guided_cross_fast already returned early on a mismatch.
  - At the renderer boundary, which has no error channel, the mask refinement is skipped (masks.rs:531, 1486). Haze falls back to its no-size map (haze.rs). merge harris finds no corners.
  - Every one of these is equal-size by construction today.
- CLI tests (apps/lightcraft-cli/tests/it/cli.rs): the header-claim sweep, and render_refuses_a_picture_past_the_address_space_limit (Linux). That test renders a valid 2.5 MB gray PNG of 20000 × 20000 (built in the test as a zlib stream of back-references) under `ulimit -v 4000000`.
- docs/whats-new.md: one Unreleased entry.
- Credit: the ideas in #3008 are by Andrew Frahn (emmertex). The commit has "Co-authored-by: Andrew Frahn <andrew@emmertex.com>", taken from that PR's non-merge commits.

## Tests, and which fail without the change
- CLI render_refuses_a_picture_past_the_address_space_limit: I stashed the crates and docs changes and kept the test. It FAILED: SIGABRT, "memory allocation of 4800000000 bytes failed". With the change it passes and exits 1 with the admission message.
- raster get_clamped_reads_a_default_from_an_image_with_no_pixels: with the old get_clamped body restored, it FAILED (panic).
- raster zip_map_of_images_of_different_sizes_is_an_error: it uses the new Result API, so it cannot compile against the old code. The old body panicked on these inputs (assert_eq).
- raster try_new_refuses_a_size_that_cannot_be_allocated: tests the new API.
- engine memory::admission tests (5), with injected memory sizes:
  - ordinary large photos are admitted on 8 GB, at full size, preview and thumbnail: 200 MP and 100 MP raws, a 400 MP panorama, a 300 MP scan, a 480 MP JPEG;
  - past twice the RAM is refused and a larger computer is not;
  - a reduced preview is admitted where full size is not;
  - the address-space limit is a hard line, and the binding limit is named;
  - the floor grows with size and saturates.
  These test new code.
- sysmem address_space_limit_reads_the_soft_limits.
- The header sweep passes before and after: the decoders' pixel limits refuse those inputs first. It is kept as a guard.

## Checks run
- cargo fmt --all: clean.
- cargo clippy --all-targets -D warnings for raster, sysmem, codecs, pipeline, merge, engine and lightcraft-cli: clean.
- Tests:
  - raster lib (70), sysmem, and codecs lib plus integration: pass;
  - merge lib (29): pass;
  - pipeline lib filtered to mask, guided and haze (107): pass;
  - engine lib, full (4078 pass, 12 ignored, RUST_TEST_THREADS=2);
  - lightcraft-cli --test it, full (48): pass.
- cargo xtask wasm: passes, with no new warnings (28 before and after).
- cargo xtask ci --quick: FAILED at the workspace clippy step, only on clippy::drop_non_drop in ui-egui test files this change does not touch: point_color_controls_tests.rs:271, history_sdk_action_tests.rs:375, date_picker/interaction_tests.rs:524 and icon_button_tests.rs:191/212/241/290. This looks like the toolchain here (clippy 1.98) on main. So ci --quick did not reach its test, layers, assets or parity steps.
- By hand, with the debug CLI and the review's 750 KB 16000×16000 RGB PNG:
  - under a 4 GB address-space limit: admitted (floor 3.07 GB), then refused by codecs try_new ("not enough memory for a 16000 × 16000 picture"), exit 1;
  - under a 6 GB limit: the decode passes, then it aborts in the renderer (see the follow-ups).

## Checks not run
- The full cargo xtask ci, and the layers, assets, parity and roots steps (no manifests, assets or crate roots changed).
- The ui-egui and mcp suites, and the full pipeline suite (filtered only).
- The Windows and macOS legs.
- No GUI screenshot of the error. It travels the same render-error path as an unreadable photo, but that was not verified visually.

## Follow-ups (not fixed here)
- The renderer has no error channel for an allocation that fails. Scenario: the 16000×16000 PNG under `ulimit -v 6000000` decodes, then aborts in frame.sample's full-size copy, at crates/pipeline/src/geometry.rs:430 (SampleMode::Copy, base.into_owned()), called from crates/pipeline/src/lib.rs:1056. pipeline::render returns Rendered, not Result. Once it has an error channel, masks.rs:531 and 1486 and haze.rs should pass SizeMismatch on instead of skipping.
- Export could add a full-size render floor (source plus sampled frame, 24 bytes a pixel of output) to its prepare check. Today too_big_for_memory (crates/engine/src/export/prepare.rs:402) refuses only enlarged exports.
- Decodes outside files::load are not admitted:
  - the mosaic-only raw decodes in export DNG (export/prepare.rs:578), cmd/convert.rs:255 and denoise/products.rs:211;
  - camera_profiles.rs:404;
  - the codec CMS and CMYK paths (codecs/src/convert.rs:275 device_samples, :357 cmyk);
  - the raw demosaic buffers inside craft-libs.
- Windows: total_ram is None there, so only the 32-bit limit applies. Reading the commit limit needs a native call in sysmem.
- crates/raster/src/lib.rs Image::new, filled and from_fn: width*height wraps in a wasm32 release build. Admission makes it unreachable from files, but try_new could replace them for header-sized callers.
- Merge canvases are sized from alignment output without admission (crates/merge).

## Draft PR
Title: Refuse a photo this computer could never hold before decoding it, and stop raster panics on empty or mismatched images

Body:
A file can state a picture size that the decoders accept but whose decode needs more memory than the app can ever get. The allocation that failed ended the app (an abort, so unsaved work was lost). LightCraft now decides, once and before decoding, whether the photo can fit. If it can't, the photo is refused with an error that names memory and says how much the photo needs.

- engine: memory::admission checks every decode in files::load, the path the app, the command line, automation and the web share. It counts only buffers every decode of that size must hold at once: the full-size float picture, and a raw's mosaic beside it. A preview of a JPEG or a binned raw is counted at the preview's size. The total is compared with what the process can ever reach: twice the computer's memory (or its container's limit), and any hard address-space limit (ulimit, 32-bit or wasm). A photo that is merely tight right now is never refused. 200 MP raws, 400 MP panoramas and 300 MP scans still open on an 8 GB computer.
- sysmem: reads the address-space and data limits from /proc/self/limits.
- raster: Image::try_new keeps the buffer it reserves. codecs uses it for the full-size float picture and alpha plane and returns a memory error instead of aborting. This costs about 15 ms on a 24 MP decode (one extra write pass).
- raster: get_clamped on an image with no pixels reads the default instead of panicking. zip_map of two different sizes is now an error its callers pass on, instead of an assert.
- Tests: the command-line hostile-input sweep gains header-claim inputs, and a render of a valid 2.5 MB PNG of 20000 × 20000 under a 4 GB address-space limit. That render aborted before this change and now exits with the memory error. Unit tests check the admission rule with injected memory sizes, including ordinary large photos that must pass.

The ideas come from #3008 by Andrew Frahn (emmertex), credited as co-author.

Not covered yet (follow-ups): the renderer has no error channel, so a photo that passes admission can still abort later in a full-size render on a machine that is short of memory. Raw decodes outside the main loader, the colour-managed and CMYK codec paths, and Windows' commit limit are also not covered.

Checks: fmt; clippy -D warnings on raster, sysmem, codecs, pipeline, merge, engine and lightcraft-cli; tests:
- raster, sysmem, codecs, merge and engine lib (full);
- pipeline lib filtered to masks, guided and haze;
- lightcraft-cli integration (full);
- the wasm check.
I confirmed the address-space test fails without the change (SIGABRT) and the get_clamped test fails on the old code. cargo xtask ci --quick stopped at clippy on drop_non_drop lints in ui-egui test files this change does not touch. Not run: the full cargo xtask ci, the ui-egui and mcp suites, and the Windows and macOS legs.

Fixes #4790
